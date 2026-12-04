//! Драйвер SQLite поверх `tvision::sqlite` (системная libsqlite3).
//!
//! URL: `sqlite:путь/к/базе.db` (файл создаётся, если его нет) или
//! `sqlite::memory:` (база в памяти, для тестов). Пустой путь (`sqlite:`)
//! — ошибка: молча открыть базу в памяти значило бы потерять данные при
//! выходе из-за опечатки в настройках.
//!
//! Ограничения нынешнего ядра (`tvision::sqlite`), которые видны здесь:
//! * результат читается целиком, `limit` обрезает уже прочитанное;
//! * BLOB читается как текст, а записать BLOB параметром нельзя;
//! * остановить идущий запрос нельзя (`interrupt` — нет);
//! * типы столбцов результата не известны (`decl_type` пустой); у таблиц
//!   они есть — из `PRAGMA table_info`.

use crate::sqlite::{Connection, SqlError as CoreError, SqlValue as CoreValue};

use crate::sql::driver::{Conn, ConnectOptions, Driver, Features, SavepointOp};
use crate::sql::error::{ErrorKind, Result, SqlError};
use crate::sql::value::{ColumnInfo, ResultSet, SqlValue};

/// Драйвер SQLite (схема `sqlite`).
pub struct SqliteDriver;

impl Driver for SqliteDriver {
    fn scheme(&self) -> &'static str {
        "sqlite"
    }

    fn connect(&self, opts: &ConnectOptions) -> Result<Box<dyn Conn>> {
        let rest = opts.url.strip_prefix("sqlite:").ok_or_else(|| SqlError::usage(format!("{}: ожидается URL вида sqlite:файл.db", opts.url)))?;
        let rest = rest.strip_prefix("//").unwrap_or(rest);
        if rest.trim().is_empty() {
            return Err(SqlError::new(ErrorKind::Connect, format!("{}: не указан файл базы (для базы в памяти — sqlite::memory:)", opts.url)));
        }
        let conn = if rest == ":memory:" { Connection::open_in_memory() } else { Connection::open(rest) };
        let conn = conn.map_err(|e| SqlError::new(ErrorKind::Connect, format!("{rest}: {}", e.msg)).with_code(e.code.to_string()))?;
        let mut c = SqliteConn { conn, returning: false };
        c.execute(&format!("PRAGMA busy_timeout = {}", opts.busy_timeout_ms), &[])?;
        // RETURNING — с SQLite 3.35.
        let v = c.query("SELECT sqlite_version()", &[], None)?;
        let ver: Vec<u32> = v.rows.first().map(|r| r.value(0usize).to_text()).unwrap_or_default().split('.').filter_map(|x| x.parse().ok()).collect();
        c.returning = ver.as_slice() >= [3, 35].as_slice();
        Ok(Box::new(c))
    }
}

/// Соединение SQLite.
pub struct SqliteConn {
    conn: Connection,
    returning: bool,
}

/// Ошибка ядра → ошибка слоя (класс — по коду SQLite и тексту).
pub(crate) fn map_error(e: CoreError) -> SqlError {
    let msg = e.msg.to_lowercase();
    let kind = match e.code {
        19 => ErrorKind::Constraint,
        5 | 6 => ErrorKind::Busy,
        9 => ErrorKind::Interrupted,
        14 | 26 => ErrorKind::Connect,
        1 if msg.contains("syntax") || msg.contains("no such") || msg.contains("incomplete input") || msg.contains("has no column") => {
            ErrorKind::Syntax
        }
        _ => ErrorKind::Other,
    };
    SqlError::new(kind, e.msg).with_code(e.code.to_string())
}

fn to_core(params: &[SqlValue]) -> Result<Vec<CoreValue>> {
    params
        .iter()
        .map(|v| match v {
            SqlValue::Null => Ok(CoreValue::Null),
            SqlValue::Int(n) => Ok(CoreValue::Int(*n)),
            SqlValue::Real(x) => Ok(CoreValue::Real(*x)),
            SqlValue::Text(s) => Ok(CoreValue::Text(s.clone())),
            SqlValue::Blob(_) => Err(SqlError::new(ErrorKind::Other, "драйвер SQLite пока не умеет передавать BLOB параметром")),
        })
        .collect()
}

fn from_core(v: CoreValue) -> SqlValue {
    match v {
        CoreValue::Null => SqlValue::Null,
        CoreValue::Int(n) => SqlValue::Int(n),
        CoreValue::Real(x) => SqlValue::Real(x),
        CoreValue::Text(s) => SqlValue::Text(s),
    }
}

impl Conn for SqliteConn {
    fn driver_name(&self) -> &'static str {
        "SQLite"
    }

    fn execute(&mut self, sql: &str, params: &[SqlValue]) -> Result<u64> {
        let p = to_core(params)?;
        self.conn.execute(sql, &p).map(|n| n as u64).map_err(|e| map_error(e).with_sql(sql))
    }

    fn query(&mut self, sql: &str, params: &[SqlValue], limit: Option<usize>) -> Result<ResultSet> {
        let p = to_core(params)?;
        let rows = self.conn.query_rows(sql, &p).map_err(|e| map_error(e).with_sql(sql))?;
        let columns = rows.columns.iter().map(|n| ColumnInfo::named(n)).collect();
        let mut data: Vec<Vec<SqlValue>> = rows.rows.into_iter().map(|r| r.into_iter().map(from_core).collect()).collect();
        let truncated = limit.is_some_and(|n| data.len() > n);
        if let Some(n) = limit {
            data.truncate(n);
        }
        Ok(ResultSet::new(columns, data, truncated))
    }

    fn begin(&mut self) -> Result<()> {
        self.execute("BEGIN", &[]).map(drop)
    }

    fn commit(&mut self) -> Result<()> {
        self.execute("COMMIT", &[]).map(drop)
    }

    fn rollback(&mut self) -> Result<()> {
        self.execute("ROLLBACK", &[]).map(drop)
    }

    fn savepoint(&mut self, name: &str, op: SavepointOp) -> Result<()> {
        let n = self.quote_ident(name);
        let sql = match op {
            SavepointOp::Create => format!("SAVEPOINT {n}"),
            SavepointOp::Release => format!("RELEASE {n}"),
            SavepointOp::RollbackTo => format!("ROLLBACK TO {n}"),
        };
        self.execute(&sql, &[]).map(drop)
    }

    fn tables(&mut self) -> Result<Vec<String>> {
        let rs = self.query("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name", &[], None)?;
        Ok(rs.rows.iter().map(|r| r.value(0usize).to_text()).collect())
    }

    fn columns(&mut self, table: &str) -> Result<Vec<ColumnInfo>> {
        let rs = self.query(&format!("PRAGMA table_info({})", self.quote_ident(table)), &[], None)?;
        if rs.is_empty() {
            return Err(SqlError::new(ErrorKind::Syntax, format!("нет таблицы «{table}»")));
        }
        Ok(rs
            .rows
            .iter()
            .map(|r| ColumnInfo {
                name: r.value("name").to_text(),
                decl_type: r.value("type").to_text(),
                not_null: r.get::<i64>("notnull").unwrap_or(0) != 0,
                primary_key: r.get::<i64>("pk").unwrap_or(0) as u32,
            })
            .collect())
    }

    fn placeholder(&self, _n: usize) -> String {
        "?".into()
    }

    fn features(&self) -> Features {
        Features { returning: self.returning, savepoints: true, last_insert_id: true, interrupt: false }
    }

    fn last_insert_id(&mut self) -> Option<i64> {
        Some(self.conn.last_insert_rowid())
    }
}
