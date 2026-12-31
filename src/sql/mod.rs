//! Слой баз данных по образцу Qt SQL: соединение, запросы с параметрами,
//! транзакции и модели для `Table`.
//!
//! Модуль включается признаком `sqlite` (вместе с [`crate::sqlite`]):
//!
//! ```toml
//! cat386-tvision = { git = "https://github.com/cat386/tvision-rs", features = ["sqlite"] }
//! ```
//!
//! | Qt                | `tvision::sql`                      |
//! |-------------------|-------------------------------------|
//! | `QSqlDatabase`    | [`Database`] (владеет соединением)  |
//! | `QSqlQuery`       | [`Query`] → [`ResultSet`] / [`Row`] |
//! | `QSqlDriver`      | [`Driver`] + [`Conn`]               |
//! | `QSqlQueryModel`  | [`SqlQueryModel`] (чтение)          |
//! | `QSqlTableModel`  | [`SqlTableModel`] (правка по ключу) |
//!
//! Модели реализуют [`crate::TableModel`], поэтому показываются обычным
//! виджетом `Table`. Встроенный драйвер — SQLite поверх [`crate::sqlite`]
//! (нужна системная libsqlite3). Другие СУБД подключаются отдельными
//! крейтами с типом, реализующим [`Driver`], через [`Database::open_with`].
//!
//! ```
//! use std::rc::Rc;
//! use tvision::sql::*;
//! use tvision::*;
//!
//! let db = Rc::new(Database::open("sqlite::memory:").unwrap());
//! db.exec("CREATE TABLE contacts (id INTEGER PRIMARY KEY, name TEXT NOT NULL, phone TEXT)", &[]).unwrap();
//! db.exec("INSERT INTO contacts (name, phone) VALUES (?, ?)", &[&"Аня", &"123-45-67"]).unwrap();
//!
//! // Результат запроса — в таблицу.
//! let found = SqlQueryModel::new();
//! found.set_query(db.query("SELECT name, phone FROM contacts WHERE name LIKE :p").bind_named("p", "А%")).unwrap();
//! let table = Table::new(Rect::new(0, 0, 40, 10), Box::new(found.clone()), None, None);
//! assert_eq!(table.model().header(1), "phone");
//! assert_eq!(table.model().cell(0, 0), "Аня");
//!
//! // Правка записи по первичному ключу — в транзакции.
//! let contacts = SqlTableModel::new(db.clone(), "contacts").unwrap();
//! contacts.select().unwrap();
//! contacts.set_value(0, 2, SqlValue::from_text("765-43-21")).unwrap();
//! assert_eq!(contacts.submit_all().unwrap(), 1);
//! let phone: String = db.query("SELECT phone FROM contacts WHERE id = 1").fetch_one().unwrap().get(0usize).unwrap();
//! assert_eq!(phone, "765-43-21");
//! ```
//!
//! Обновление экрана: `Table` спрашивает модель только о видимых ячейках
//! и сама об изменениях не узнаёт. Модели увеличивают `revision()` при
//! каждом изменении данных; окно в `idle` сравнивает его с запомненным и
//! вызывает `Table::refresh()` (см. пример `sql_contacts`).

mod database;
pub mod driver;
mod error;
mod job;
pub mod params;
mod query_model;
#[cfg(feature = "sqlite")]
pub mod sqlite;
mod table_model;
mod value;

pub use database::{Database, Query, Transaction};
pub use driver::{Conn, ConnectOptions, Driver, Features, SavepointOp};
pub use error::{ErrorKind, Result, SqlError};
pub use job::QueryJob;
pub use query_model::SqlQueryModel;
pub use table_model::{EditStrategy, SqlTableModel};
pub use value::{Affinity, ColumnIndex, ColumnInfo, FromSql, ResultParts, ResultSet, Row, SqlValue, ToSql};

impl SqlValue {
    /// Текстовое значение.
    pub fn from_text(s: &str) -> SqlValue {
        SqlValue::Text(s.to_string())
    }
}

impl From<&str> for SqlValue {
    fn from(s: &str) -> SqlValue {
        SqlValue::Text(s.to_string())
    }
}
impl From<String> for SqlValue {
    fn from(s: String) -> SqlValue {
        SqlValue::Text(s)
    }
}
impl From<i64> for SqlValue {
    fn from(n: i64) -> SqlValue {
        SqlValue::Int(n)
    }
}
impl From<f64> for SqlValue {
    fn from(x: f64) -> SqlValue {
        SqlValue::Real(x)
    }
}
