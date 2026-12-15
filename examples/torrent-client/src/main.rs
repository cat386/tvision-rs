//! Текстовый клиент загрузки торрентов.
//!
//! Интерфейс — tvision (Turbo Vision). Закачку выполняет librqbit
//! в фоновом потоке; сюда приходят только снимки прогресса.
//!
//! ```text
//! cargo run --manifest-path examples/torrent-client/Cargo.toml
//! ```
//!
//! Из каталога `examples/torrent-client` достаточно `cargo run`.
//! Настройки: `torrent-client.json` рядом с исполнимым файлом
//! (или путь первым аргументом).

mod engine;
mod model;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tvision::*;

use engine::{Engine, Job, Note, CM_REFRESH};
use model::{install_table, prepare, split_desktop, Rows};
use settings::{absolute, Settings};

const CM_ADD: u16 = 200;
const CM_PAUSE: u16 = 201;
const CM_RESUME: u16 = 202;
const CM_REMOVE: u16 = 203;
const CM_SETTINGS: u16 = 204;
const CM_BROWSE: u16 = 205;

struct Client {
    settings: Settings,
    settings_path: PathBuf,
    engine: Engine,
    rows: Arc<Rows>,
    downloads: ViewId,
    table: ViewId,
    log: ViewId,
    stopped: bool,
}

impl Client {
    fn open(app: &mut Program, settings: Settings, settings_path: PathBuf, engine: Engine) -> Self {
        let rows = Rows::shared();
        let size = app.desktop().group.vs.size;
        let mut downloads = Window::new(split_desktop(size, false), &format!("Загрузки — {}", settings.download_dir.display()), 1);
        let table = install_table(&mut downloads, Arc::clone(&rows));
        let downloads = app.insert_window(downloads);

        let mut journal = Window::new(split_desktop(size, true), "Журнал", 2);
        let vertical = journal.standard_scroll_bar(true);
        let horizontal = journal.standard_scroll_bar(false);
        let mut log = LogView::new(journal.interior(), Some(vertical), Some(horizontal), 2000, 1024 * 1024);
        log.table.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let log = journal.add(log);
        app.insert_window(journal);
        app.focus(table);

        let client = Client { settings, settings_path, engine, rows, downloads, table, log, stopped: false };
        client.log(app, LogLevel::Info, "Запуск сессии…");
        client
    }

    fn log(&self, app: &mut Program, level: LogLevel, text: &str) {
        let id = self.log;
        app.group.call_on(id, &mut app.ctx, &mut |view, ctx| {
            if let Some(log) = view.as_any_mut().downcast_mut::<LogView>() {
                log.push(level, text);
                log.sync(ctx);
            }
        });
    }

    fn retitle(&self, app: &mut Program) {
        if let Some(window) = app.find_mut::<Window>(self.downloads) {
            window.title = format!("Загрузки — {}", self.settings.download_dir.display());
        }
    }

    fn poll(&mut self, app: &mut Program) {
        loop {
            match self.engine.try_note() {
                Ok(Note::Log { level, text }) => self.log(app, level, &text),
                Ok(Note::Rows(rows)) => self.apply_rows(app, rows),
                Ok(Note::Fatal(text)) => {
                    self.log(app, LogLevel::Error, &text);
                    if app.modal_top().is_none() {
                        message_box(app, &text, mf::ERROR | mf::OK_BUTTON);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if !self.stopped {
                        self.stopped = true;
                        self.log(app, LogLevel::Error, "Движок остановился.");
                    }
                    break;
                }
            }
        }
    }

    fn apply_rows(&mut self, app: &mut Program, rows: Vec<model::Row>) {
        let keep = app.find::<Table>(self.table).map(|table| table.cursor().0).and_then(|index| self.rows.lock().get(index).map(|row| row.id));
        *self.rows.lock() = rows;
        let index = keep.and_then(|id| self.rows.lock().iter().position(|row| row.id == id));
        let table_id = self.table;
        app.group.call_on(table_id, &mut app.ctx, &mut |view, _ctx| {
            let Some(table) = view.as_any_mut().downcast_mut::<Table>() else { return };
            table.refresh();
            if let Some(index) = index {
                table.set_cursor(index, 0);
            }
        });
    }

    fn selected(&self, app: &Program) -> Option<model::Row> {
        let index = app.find::<Table>(self.table)?.cursor().0;
        self.rows.lock().get(index).cloned()
    }

    fn enqueue(&mut self, app: &mut Program, source: &str, dir: &Path) {
        let dir = absolute(dir);
        let prepared = match prepare(source) {
            Ok(prepared) => prepared,
            Err(e) => {
                message_box(app, &e, mf::ERROR | mf::OK_BUTTON);
                return;
            }
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            message_box(app, &format!("{}: {e}", dir.display()), mf::ERROR | mf::OK_BUTTON);
            return;
        }
        let label = match &prepared {
            model::Prepared::Url(url) => url.clone(),
            model::Prepared::File { name, .. } => name.clone(),
        };
        if let Err(e) = self.engine.send(Job::Add { source: prepared, dir: dir.clone() }) {
            message_box(app, &e, mf::ERROR | mf::OK_BUTTON);
            return;
        }
        self.log(app, LogLevel::Info, &format!("В очередь: {label} → {}", dir.display()));
    }

    fn add(&mut self, app: &mut Program) {
        let mut dlg = Dialog::centered(64, 13, "Добавить");
        let source = dlg.add(InputLine::new(Rect::new(2, 3, 49, 4), 4096));
        dlg.add(Label::new(Rect::new(2, 2, 48, 3), "~M~agnet-ссылка или файл .torrent", Some(source)));
        dlg.add(Button::new(Rect::new(50, 2, 62, 4), "~Ф~айл…", CM_BROWSE, bf::NORMAL));
        let dir = dlg.add(InputLine::new(Rect::new(2, 6, 62, 7), 1024));
        dlg.add(Label::new(Rect::new(2, 5, 20, 6), "~К~аталог", Some(dir)));
        dlg.add(Button::new(Rect::new(16, 9, 28, 11), "O~K~", cm::OK, bf::DEFAULT));
        dlg.add(Button::new(Rect::new(32, 9, 46, 11), "Отмена", cm::CANCEL, bf::NORMAL));
        if let Some(line) = dlg.win.group.find_mut::<InputLine>(dir) {
            line.set_text(&self.settings.download_dir.display().to_string());
        }
        dlg.select(source);

        // Кнопка «Файл…» не закрывает диалог: команда доходит сюда, пока он модальный.
        app.modal_hook = Some(Box::new(move |program, ev| {
            if ev.command() != Some(CM_BROWSE) {
                return;
            }
            ev.clear();
            let (cmd, file) = program.exec_dialog(FileDialog::new("*.torrent", "Файл торрента", "~И~мя", fd::OPEN_BUTTON | fd::DRIVE_BUTTON, 1));
            if cmd == cm::FILE_OPEN {
                let name = file.file_name();
                if let Some(line) = program.find_mut::<InputLine>(source) {
                    line.set_text(&name.display().to_string());
                }
            }
        }));
        let (cmd, dlg) = app.exec_dialog_idle(dlg, |program, _| {
            self.poll(program);
            None
        });
        app.modal_hook = None;
        if cmd != cm::OK {
            return;
        }
        let source_text = dlg.win.group.find::<InputLine>(source).map(|line| line.text()).unwrap_or_default();
        let dir_text = dlg.win.group.find::<InputLine>(dir).map(|line| line.text()).unwrap_or_default();
        self.enqueue(app, source_text.trim(), Path::new(dir_text.trim()));
    }

    fn pause(&mut self, app: &mut Program, pause: bool) {
        let Some(row) = self.selected(app) else {
            message_box(app, "Выберите загрузку в таблице.", mf::WARNING | mf::OK_BUTTON);
            return;
        };
        let job = if pause { Job::Pause(row.id) } else { Job::Resume(row.id) };
        if let Err(e) = self.engine.send(job) {
            message_box(app, &e, mf::ERROR | mf::OK_BUTTON);
        }
    }

    fn remove(&mut self, app: &mut Program) {
        let Some(row) = self.selected(app) else {
            message_box(app, "Выберите загрузку в таблице.", mf::WARNING | mf::OK_BUTTON);
            return;
        };
        let text = format!("Убрать «{}» из списка?\nФайл на диске останется.", row.name);
        if message_box(app, &text, mf::CONFIRMATION | mf::YES_BUTTON | mf::NO_BUTTON) != cm::YES {
            return;
        }
        if let Err(e) = self.engine.send(Job::Remove(row.id)) {
            message_box(app, &e, mf::ERROR | mf::OK_BUTTON);
        }
    }

    fn edit_settings(&mut self, app: &mut Program) {
        let mut dlg = Dialog::centered(62, 10, "Настройки");
        let dir = dlg.add(InputLine::new(Rect::new(2, 3, 60, 4), 1024));
        dlg.add(Label::new(Rect::new(2, 2, 40, 3), "~К~аталог загрузок", Some(dir)));
        dlg.add(Button::new(Rect::new(14, 6, 26, 8), "O~K~", cm::OK, bf::DEFAULT));
        dlg.add(Button::new(Rect::new(30, 6, 44, 8), "Отмена", cm::CANCEL, bf::NORMAL));
        if let Some(line) = dlg.win.group.find_mut::<InputLine>(dir) {
            line.set_text(&self.settings.download_dir.display().to_string());
        }
        dlg.select(dir);
        let (cmd, dlg) = app.exec_dialog_idle(dlg, |program, _| {
            self.poll(program);
            None
        });
        if cmd != cm::OK {
            return;
        }
        let text = dlg.win.group.find::<InputLine>(dir).map(|line| line.text()).unwrap_or_default();
        let path = absolute(Path::new(text.trim()));
        if path.as_os_str().is_empty() {
            message_box(app, "Укажите каталог загрузок.", mf::ERROR | mf::OK_BUTTON);
            return;
        }
        if let Err(e) = std::fs::create_dir_all(&path) {
            message_box(app, &format!("{}: {e}", path.display()), mf::ERROR | mf::OK_BUTTON);
            return;
        }
        let mut next = self.settings.clone();
        next.download_dir = path;
        if let Err(e) = next.save(&self.settings_path) {
            message_box(app, &e, mf::ERROR | mf::OK_BUTTON);
            return;
        }
        self.settings = next;
        self.retitle(app);
        self.log(app, LogLevel::Info, &format!("Каталог загрузок: {}", self.settings.download_dir.display()));
    }
}

impl AppHandler for Client {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        self.poll(app);
        match ev.command() {
            Some(CM_ADD) => self.add(app),
            Some(CM_PAUSE) => self.pause(app, true),
            Some(CM_RESUME) => self.pause(app, false),
            Some(CM_REMOVE) => self.remove(app),
            Some(CM_SETTINGS) => self.edit_settings(app),
            Some(CM_REFRESH) => {}
            _ => return,
        }
        ev.clear();
    }

    fn idle(&mut self, app: &mut Program) {
        self.poll(app);
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let settings_path = std::env::args_os().nth(1).map(PathBuf::from).unwrap_or_else(Settings::default_path);
    let settings = Settings::read(&settings_path).map_err(std::io::Error::other)?;
    let menu = Menu::new().submenu(
        "~З~агрузка",
        Menu::new()
            .item_key("~Д~обавить", CM_ADD, kb::F2, "F2")
            .item_key("~П~ауза", CM_PAUSE, kb::f(3), "F3")
            .item_key("П~р~одолжить", CM_RESUME, kb::f(4), "F4")
            .item_key("~У~далить из списка", CM_REMOVE, kb::key(Key::Del), "Del")
            .separator()
            .item_key("~Н~астройки", CM_SETTINGS, kb::f(6), "F6")
            .separator()
            .item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt-X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Добавить", kb::F2, CM_ADD),
        StatusItem::new("~F3~ Пауза", kb::f(3), CM_PAUSE),
        StatusItem::new("~F4~ Продолжить", kb::f(4), CM_RESUME),
        StatusItem::new("~Del~ Удалить", kb::key(Key::Del), CM_REMOVE),
        StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    let engine = Engine::start(settings.download_dir.clone(), Settings::session_dir(&settings_path), app.event_proxy());
    let mut client = Client::open(&mut app, settings, settings_path, engine);
    app.run(&mut client);
    client.stopped = true;
    client.engine.shutdown();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Prepared, Row};
    use tvision::platform::HeadlessBackend;

    #[test]
    fn table_shows_progress_and_add_queues_magnet() {
        let dir = std::env::temp_dir().join(format!("torrent-client-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (engine, mut jobs, _notes) = Engine::pair();
        let mut app = Program::new(Box::new(HeadlessBackend::new(100, 30)), None, None);
        let mut client = Client::open(&mut app, Settings { download_dir: dir.clone() }, dir.join("torrent-client.json"), engine);
        client.apply_rows(&mut app, vec![Row { id: 3, name: "Пример".into(), total: 2048, done: 512, speed: 1024, state: "Загрузка".into() }]);
        app.redraw();
        let text = app.screen_text();
        assert!(text.contains("Пример"), "{text}");
        assert!(text.contains("Загрузка"), "{text}");
        assert!(text.contains("25%"), "{text}");
        client.enqueue(&mut app, "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567", &dir);
        match jobs.try_recv().expect("команда добавления") {
            Job::Add { source: Prepared::Url(url), dir: target } => {
                assert!(url.starts_with("magnet:"));
                assert_eq!(target, absolute(&dir));
            }
            other => panic!("{other:?}"),
        }
        client.stopped = true;
        drop(client);
        let _ = std::fs::remove_dir_all(dir);
    }
}
