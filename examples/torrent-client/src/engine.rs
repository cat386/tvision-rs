//! Сессия librqbit в фоновом потоке.
//!
//! UI держит только канал команд и снимки статистики. Протокол, DHT
//! и запись кусков на диск выполняет librqbit.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerOptions, Session, SessionOptions, SessionPersistenceConfig,
    TorrentStats, TorrentStatsState,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tvision::{Event, EventProxy, LogLevel};

use crate::model::{Prepared, Row};
use crate::settings::path_str;

/// Фоновый поток просит интерфейс прочитать новые сообщения сессии.
pub const CM_REFRESH: u16 = 206;

#[derive(Debug)]
pub enum Job {
    Add {
        source: Prepared,
        dir: PathBuf,
    },
    Pause(usize),
    Resume(usize),
    /// Убрать из списка сессии. Файлы в каталоге загрузок не удаляются.
    Remove(usize),
    Stop,
}

pub enum Note {
    Log { level: LogLevel, text: String },
    Rows(Vec<Row>),
    Fatal(String),
}

pub struct Engine {
    jobs: UnboundedSender<Job>,
    notes: Receiver<Note>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(download_dir: PathBuf, session_dir: PathBuf, proxy: EventProxy) -> Self {
        let (jobs, job_rx) = tokio::sync::mpsc::unbounded_channel();
        let (note_tx, notes) = mpsc::channel();
        let note_for_spawn = note_tx.clone();
        let thread = match std::thread::Builder::new().name("torrent-session".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().thread_name("torrent-worker").build() {
                Ok(runtime) => runtime,
                Err(e) => {
                    let _ = note_for_spawn.send(Note::Fatal(format!("Не удалось запустить runtime: {e}")));
                    wake(&proxy);
                    return;
                }
            };
            runtime.block_on(session_loop(download_dir, session_dir, job_rx, note_for_spawn, proxy));
        }) {
            Ok(thread) => Some(thread),
            Err(e) => {
                let _ = note_tx.send(Note::Fatal(format!("Не удалось запустить поток сессии: {e}")));
                None
            }
        };
        Engine { jobs, notes, thread }
    }

    /// Канал без потока — проверки интерфейса не поднимают DHT.
    #[cfg(test)]
    pub fn pair() -> (Self, UnboundedReceiver<Job>, Sender<Note>) {
        let (jobs, job_rx) = tokio::sync::mpsc::unbounded_channel();
        let (note_tx, notes) = mpsc::channel();
        (Engine { jobs, notes, thread: None }, job_rx, note_tx)
    }

    pub fn send(&self, job: Job) -> Result<(), String> {
        self.jobs.send(job).map_err(|_| "Движок не принимает команды.".into())
    }

    pub fn try_note(&self) -> Result<Note, std::sync::mpsc::TryRecvError> {
        self.notes.try_recv()
    }

    pub fn shutdown(&mut self) {
        let _ = self.jobs.send(Job::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn wake(proxy: &EventProxy) {
    let _ = proxy.send(Event::command_event(CM_REFRESH));
}

fn emit(notes: &Sender<Note>, proxy: &EventProxy, note: Note) {
    let _ = notes.send(note);
    wake(proxy);
}

async fn session_loop(download_dir: PathBuf, session_dir: PathBuf, mut jobs: UnboundedReceiver<Job>, notes: Sender<Note>, proxy: EventProxy) {
    let _ = librqbit::try_increase_nofile_limit();
    if let Err(e) = std::fs::create_dir_all(&download_dir) {
        emit(&notes, &proxy, Note::Fatal(format!("Каталог загрузок {}: {e}", download_dir.display())));
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&session_dir) {
        emit(&notes, &proxy, Note::Fatal(format!("Каталог сессии {}: {e}", session_dir.display())));
        return;
    }
    let session = match Session::new_with_opts(download_dir.clone(), session_options(session_dir)).await {
        Ok(session) => session,
        Err(e) => {
            emit(&notes, &proxy, Note::Fatal(format!("Не удалось запустить сессию:\n{e:#}")));
            return;
        }
    };
    emit(&notes, &proxy, Note::Log { level: LogLevel::Info, text: format!("Сессия запущена. Каталог: {}", download_dir.display()) });

    let mut tick = tokio::time::interval(Duration::from_millis(700));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut prev: HashMap<usize, String> = HashMap::new();
    let mut last_rows = Vec::new();
    let mut primed = false;
    loop {
        tokio::select! {
            job = jobs.recv() => {
                match job {
                    None | Some(Job::Stop) => break,
                    Some(job) => {
                        let session = session.clone();
                        let notes = notes.clone();
                        let proxy = proxy.clone();
                        tokio::spawn(async move { run_job(session, job, notes, proxy).await });
                    }
                }
            }
            _ = tick.tick() => publish(&session, &notes, &proxy, &mut prev, &mut last_rows, &mut primed),
        }
    }
    session.stop().await;
    emit(&notes, &proxy, Note::Log { level: LogLevel::Info, text: "Сессия остановлена.".into() });
}

fn session_options(session_dir: PathBuf) -> SessionOptions {
    SessionOptions {
        // Без listen трекеры получают порт 0 и часть из них не отдаёт пиров.
        listen: Some(ListenerOptions::default()),
        // DHT нужен для magnet. Его базу не кладём в домашний каталог пользователя.
        dht: Some(DhtSessionConfig { persistence: None, ..Default::default() }),
        persistence: Some(SessionPersistenceConfig::Json { folder: Some(session_dir) }),
        fastresume: true,
        ..Default::default()
    }
}

async fn run_job(session: std::sync::Arc<Session>, job: Job, notes: Sender<Note>, proxy: EventProxy) {
    match job {
        Job::Add { source, dir } => add(&session, source, dir, &notes, &proxy).await,
        Job::Pause(id) => set_paused(&session, id, true, &notes, &proxy).await,
        Job::Resume(id) => set_paused(&session, id, false, &notes, &proxy).await,
        Job::Remove(id) => remove(&session, id, &notes, &proxy).await,
        Job::Stop => {}
    }
}

async fn add(session: &std::sync::Arc<Session>, source: Prepared, dir: PathBuf, notes: &Sender<Note>, proxy: &EventProxy) {
    if let Err(e) = std::fs::create_dir_all(&dir) {
        emit(notes, proxy, Note::Log { level: LogLevel::Error, text: format!("{}: {e}", dir.display()) });
        return;
    }
    let output = match path_str(&dir) {
        Ok(text) => text.to_string(),
        Err(e) => {
            emit(notes, proxy, Note::Log { level: LogLevel::Error, text: e });
            return;
        }
    };
    let label = match &source {
        Prepared::Url(url) => url.clone(),
        Prepared::File { name, .. } => name.clone(),
    };
    let add = match source {
        Prepared::Url(url) => AddTorrent::from_url(url),
        Prepared::File { bytes, .. } => AddTorrent::from_bytes(bytes),
    };
    let opts = AddTorrentOptions { overwrite: true, output_folder: Some(output), ..Default::default() };
    match session.add_torrent(add, Some(opts)).await {
        Ok(AddTorrentResponse::Added(_, handle)) => {
            emit(notes, proxy, Note::Log { level: LogLevel::Info, text: format!("Добавлено: {}", display_name(&handle)) });
        }
        Ok(AddTorrentResponse::AlreadyManaged(_, handle)) => {
            emit(notes, proxy, Note::Log { level: LogLevel::Warning, text: format!("Уже в списке: {}", display_name(&handle)) });
        }
        Ok(AddTorrentResponse::ListOnly(_)) => {
            emit(
                notes,
                proxy,
                Note::Log {
                    level: LogLevel::Warning, text: format!("Торрент только просмотрен, загрузка не начата: {label}")
                },
            );
        }
        Err(e) => emit(notes, proxy, Note::Log { level: LogLevel::Error, text: format!("Не удалось добавить {label}:\n{e:#}") }),
    }
}

async fn set_paused(session: &std::sync::Arc<Session>, id: usize, pause: bool, notes: &Sender<Note>, proxy: &EventProxy) {
    let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
        emit(notes, proxy, Note::Log { level: LogLevel::Warning, text: format!("Нет загрузки {id}.") });
        return;
    };
    let name = display_name(&handle);
    let result = if pause { session.pause(&handle).await } else { session.unpause(&handle).await };
    match result {
        Ok(()) => {
            let verb = if pause { "Пауза" } else { "Продолжено" };
            emit(notes, proxy, Note::Log { level: LogLevel::Info, text: format!("{verb}: {name}") });
        }
        Err(e) => emit(notes, proxy, Note::Log { level: LogLevel::Error, text: format!("{name}: {e:#}") }),
    }
}

async fn remove(session: &Session, id: usize, notes: &Sender<Note>, proxy: &EventProxy) {
    let name = session.get(TorrentIdOrHash::Id(id)).as_ref().map(|handle| display_name(handle)).unwrap_or_else(|| format!("{id}"));
    match session.delete(TorrentIdOrHash::Id(id), false).await {
        Ok(()) => emit(
            notes,
            proxy,
            Note::Log {
                level: LogLevel::Info, text: format!("Убрано из списка (файлы на диске сохранены): {name}")
            },
        ),
        Err(e) => emit(notes, proxy, Note::Log { level: LogLevel::Error, text: format!("Не удалось убрать {name}: {e:#}") }),
    }
}

fn publish(
    session: &Session,
    notes: &Sender<Note>,
    proxy: &EventProxy,
    prev: &mut HashMap<usize, String>,
    last_rows: &mut Vec<Row>,
    primed: &mut bool,
) {
    let rows = snapshot(session);
    if *primed {
        for row in &rows {
            if prev.get(&row.id) != Some(&row.state) {
                emit(notes, proxy, Note::Log { level: LogLevel::Info, text: format!("{}: {}", row.name, row.state) });
            }
        }
    } else {
        emit(notes, proxy, Note::Log { level: LogLevel::Info, text: format!("В сессии загрузок: {}", rows.len()) });
        *primed = true;
    }
    *prev = rows.iter().map(|row| (row.id, row.state.clone())).collect();
    if rows != *last_rows {
        *last_rows = rows.clone();
        emit(notes, proxy, Note::Rows(rows));
    }
}

fn snapshot(session: &Session) -> Vec<Row> {
    let mut rows = session.with_torrents(|torrents| {
        torrents
            .map(|(id, handle)| {
                let stats = handle.stats();
                Row {
                    id,
                    name: display_name(handle),
                    total: stats.total_bytes,
                    done: stats.progress_bytes,
                    speed: stats.live.as_ref().map(|live| live.download_speed.as_bytes()).unwrap_or(0),
                    state: state_text(&stats),
                }
            })
            .collect::<Vec<_>>()
    });
    rows.sort_by_key(|row| row.id);
    rows
}

fn display_name(handle: &librqbit::ManagedTorrent) -> String {
    handle.name().filter(|name| !name.is_empty()).unwrap_or_else(|| "Без имени".into())
}

fn state_text(stats: &TorrentStats) -> String {
    if stats.finished {
        return match &stats.state {
            TorrentStatsState::Paused | TorrentStatsState::Initializing { paused: true } => "Готово, пауза".into(),
            TorrentStatsState::Error => error_text(stats),
            _ => "Готово".into(),
        };
    }
    match &stats.state {
        TorrentStatsState::Initializing { paused: true } | TorrentStatsState::Paused => "Пауза".into(),
        TorrentStatsState::Initializing { paused: false } => "Проверка".into(),
        TorrentStatsState::Live => "Загрузка".into(),
        TorrentStatsState::Error => error_text(stats),
    }
}

fn error_text(stats: &TorrentStats) -> String {
    match stats.error.as_deref() {
        Some(text) => {
            let mut short: String = text.chars().take(80).collect();
            if text.chars().count() > 80 {
                short.push('…');
            }
            format!("Ошибка: {short}")
        }
        None => "Ошибка".into(),
    }
}
