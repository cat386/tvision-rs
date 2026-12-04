//! Контракт драйвера СУБД.
//!
//! Драйвер — это фабрика соединений ([`Driver`]) и само соединение
//! ([`Conn`]). Всё, что выше ([`crate::sql::Database`], запросы, транзакции,
//! модели), написано только через этот контракт. Драйвер SQLite — в
//! [`crate::sql::sqlite`]; другие СУБД подключаются отдельными крейтами:
//! `Database::open_with(&PgDriver, opts)`.

use std::fmt;
use std::sync::Arc;

use crate::sql::error::Result;
use crate::sql::value::{ColumnInfo, ResultSet, SqlValue};

/// Что умеет соединение.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Features {
    /// `INSERT … RETURNING`.
    pub returning: bool,
    /// `SAVEPOINT` (вложенные транзакции).
    pub savepoints: bool,
    /// Номер последней вставленной строки без `RETURNING`.
    pub last_insert_id: bool,
    /// Долгий запрос можно остановить из другого потока.
    pub interrupt: bool,
}

/// Действие с точкой сохранения.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavepointOp {
    Create,
    Release,
    RollbackTo,
}

/// Параметры подключения. `Clone + Send`: по ним фоновый поток открывает
/// своё соединение.
#[derive(Clone)]
pub struct ConnectOptions {
    /// `sqlite:путь/к/файлу.db`, `sqlite::memory:`, `postgres://…`.
    pub url: String,
    /// Сколько ждать, если база занята (SQLite: `busy_timeout`), мс.
    pub busy_timeout_ms: u32,
    /// Свой драйвер (не встроенный); `None` — выбрать по схеме URL.
    pub driver: Option<Arc<dyn Driver>>,
}

impl ConnectOptions {
    pub fn new(url: &str) -> ConnectOptions {
        ConnectOptions { url: url.to_string(), busy_timeout_ms: 2000, driver: None }
    }

    pub fn busy_timeout(mut self, ms: u32) -> ConnectOptions {
        self.busy_timeout_ms = ms;
        self
    }

    pub fn driver(mut self, d: Arc<dyn Driver>) -> ConnectOptions {
        self.driver = Some(d);
        self
    }

    /// База в памяти (`sqlite::memory:`): видна только своему соединению,
    /// поэтому в фоновом потоке ([`crate::sql::QueryJob`]) её не прочитать.
    pub fn is_in_memory(&self) -> bool {
        self.url.ends_with(":memory:")
    }

    /// Схема URL: всё до первого `:` (`sqlite`, `postgres`).
    pub fn scheme(&self) -> &str {
        self.url.split(':').next().unwrap_or("")
    }
}

impl fmt::Debug for ConnectOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectOptions").field("url", &self.url).field("busy_timeout_ms", &self.busy_timeout_ms).finish()
    }
}

/// Фабрика соединений.
pub trait Driver: Send + Sync {
    /// Схема URL, которую понимает драйвер.
    fn scheme(&self) -> &'static str;
    fn connect(&self, opts: &ConnectOptions) -> Result<Box<dyn Conn>>;
}

/// Открытое соединение. Методы получают SQL уже с заполнителями драйвера
/// ([`Conn::placeholder`]) и значения по порядку.
pub trait Conn {
    /// Имя драйвера для сообщений.
    fn driver_name(&self) -> &'static str;
    /// Команда без результата; число изменённых строк.
    fn execute(&mut self, sql: &str, params: &[SqlValue]) -> Result<u64>;
    /// Запрос со строками. `limit` — не больше стольких строк (лишние не
    /// читаются, если драйвер умеет; признак `truncated` — в результате).
    fn query(&mut self, sql: &str, params: &[SqlValue], limit: Option<usize>) -> Result<ResultSet>;
    fn begin(&mut self) -> Result<()>;
    fn commit(&mut self) -> Result<()>;
    fn rollback(&mut self) -> Result<()>;
    fn savepoint(&mut self, name: &str, op: SavepointOp) -> Result<()>;
    /// Таблицы базы (без служебных).
    fn tables(&mut self) -> Result<Vec<String>>;
    /// Столбцы таблицы: имя, тип, `NOT NULL`, место в первичном ключе.
    fn columns(&mut self, table: &str) -> Result<Vec<ColumnInfo>>;
    /// Заполнитель n-го (с 1) значения: `?` или `$n`.
    fn placeholder(&self, n: usize) -> String;
    /// Имя таблицы или столбца в кавычках.
    fn quote_ident(&self, name: &str) -> String {
        format!("\"{}\"", name.replace('"', "\"\""))
    }
    fn features(&self) -> Features;
    /// Номер последней вставленной строки (если [`Features::last_insert_id`]).
    fn last_insert_id(&mut self) -> Option<i64> {
        None
    }
    /// Функция остановки текущего запроса из другого потока.
    fn interrupt_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        None
    }
}

/// Встроенные драйверы по схеме URL.
pub fn builtin(scheme: &str) -> Option<Arc<dyn Driver>> {
    match scheme {
        #[cfg(feature = "sqlite")]
        "sqlite" => Some(Arc::new(crate::sql::sqlite::SqliteDriver)),
        _ => None,
    }
}
