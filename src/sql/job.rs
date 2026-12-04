//! [`QueryJob`] — долгий запрос в фоновом потоке, чтобы интерфейс не
//! замирал.
//!
//! Цикл событий tvision-rs однопоточный: запрос, выполняемый прямо в
//! обработчике команды, останавливает перерисовку и клавиши до своего
//! конца. `QueryJob` открывает в потоке **своё** соединение (по
//! [`ConnectOptions`]; `Database` между потоками не переносится),
//! выполняет запрос и присылает результат по каналу. Приложение забирает
//! его в `AppHandler::idle` (или по таймеру) методом [`QueryJob::poll`].
//!
//! Отмена: [`QueryJob::cancel`] останавливает запрос, если драйвер умеет
//! (`Features::interrupt`); иначе результат просто будет выброшен —
//! поток доработает сам. Записывать в фоне не нужно: короткие правки идут
//! в основном соединении, в его транзакции.
//!
//! База в памяти (`sqlite::memory:`) видна только своему соединению:
//! поток открыл бы новую пустую базу. Поэтому для неё `QueryJob` сразу
//! возвращает ошибку [`ErrorKind::Usage`] — такие базы читают синхронно.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::sql::database::Database;
use crate::sql::driver::ConnectOptions;
use crate::sql::error::{ErrorKind, Result, SqlError};
use crate::sql::value::{ResultParts, ResultSet, SqlValue};

type Interrupt = Arc<dyn Fn() + Send + Sync>;

/// Запрос в фоновом потоке.
pub struct QueryJob {
    rx: Receiver<Result<ResultParts>>,
    cancelled: Arc<AtomicBool>,
    interrupt: Arc<Mutex<Option<Interrupt>>>,
    handle: Option<JoinHandle<()>>,
    finished: bool,
}

impl QueryJob {
    /// Начать запрос `sql` с позиционными параметрами; не больше `limit` строк.
    pub fn spawn(opts: ConnectOptions, sql: &str, params: Vec<SqlValue>, limit: Option<usize>) -> QueryJob {
        let (tx, rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let interrupt: Arc<Mutex<Option<Interrupt>>> = Arc::new(Mutex::new(None));
        let sql = sql.to_string();
        let handle = {
            let interrupt = interrupt.clone();
            std::thread::spawn(move || {
                let run = || -> Result<ResultParts> {
                    if opts.is_in_memory() {
                        return Err(SqlError::usage(
                            "база в памяти видна только своему соединению: фоновый поток открыл бы пустую базу; выполните запрос синхронно",
                        ));
                    }
                    let db = Database::connect(&opts)?;
                    *interrupt.lock().unwrap_or_else(|e| e.into_inner()) = db.interrupt_handle();
                    let mut q = db.query(&sql);
                    for p in params {
                        q = q.bind(p);
                    }
                    if let Some(n) = limit {
                        q = q.limit(n);
                    }
                    Ok(q.fetch_all()?.into_parts())
                };
                let _ = tx.send(run());
            })
        };
        QueryJob { rx, cancelled, interrupt, handle: Some(handle), finished: false }
    }

    /// Результат, если он готов. После отмены — всегда `None`.
    pub fn poll(&mut self) -> Option<Result<ResultSet>> {
        if self.finished || self.cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let r = match self.rx.try_recv() {
            Ok(r) => r.map(ResultSet::from),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(SqlError::new(ErrorKind::Other, "фоновый запрос прервался из-за внутренней ошибки")),
        };
        self.finished = true;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        Some(r)
    }

    /// Ждать результат (для тестов и программ без интерфейса).
    pub fn wait(mut self) -> Result<ResultSet> {
        let r = self.rx.recv().unwrap_or_else(|_| Err(SqlError::new(ErrorKind::Other, "фоновый запрос прервался")));
        self.finished = true;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        r.map(ResultSet::from)
    }

    /// Запрос ещё идёт.
    pub fn is_running(&self) -> bool {
        !self.finished && !self.cancelled.load(Ordering::Relaxed)
    }

    /// Отменить: остановить, если драйвер умеет, иначе забыть результат.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(f) = self.interrupt.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            f();
        }
    }
}
