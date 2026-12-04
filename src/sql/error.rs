//! Ошибки: один тип для всех драйверов, класс ошибки — для `match`.

use std::fmt;

/// Класс ошибки: по нему приложение решает, что сказать пользователю.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// Не удалось открыть базу или соединение потеряно.
    Connect,
    /// Ошибка в тексте запроса (синтаксис, нет таблицы или столбца).
    Syntax,
    /// Нарушено ограничение: `UNIQUE`, `NOT NULL`, `CHECK`, внешний ключ.
    Constraint,
    /// База занята (другая программа пишет); можно повторить позже.
    Busy,
    /// Запрос должен был вернуть строку, а вернул ноль.
    NoRows,
    /// Значение нельзя прочитать в нужный тип (или нет такого столбца).
    Type {
        column: String,
    },
    /// Запись изменилась или удалена, пока её правили (изменено не 1 строк).
    Conflict,
    /// Запрос остановлен.
    Interrupted,
    /// Неверное использование API (параметр не задан, транзакции не по порядку…).
    Usage,
    Other,
}

/// Ошибка базы данных.
#[derive(Clone, Debug, PartialEq)]
pub struct SqlError {
    pub kind: ErrorKind,
    /// Код драйвера как есть: `"19"` у SQLite, SQLSTATE `"23505"` у PostgreSQL.
    pub code: Option<String>,
    /// Текст сообщения.
    pub message: String,
    /// Текст запроса, на котором случилась ошибка.
    pub sql: Option<String>,
}

impl SqlError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> SqlError {
        SqlError { kind, code: None, message: message.into(), sql: None }
    }

    pub fn usage(message: impl Into<String>) -> SqlError {
        SqlError::new(ErrorKind::Usage, message)
    }

    pub fn with_code(mut self, code: impl Into<String>) -> SqlError {
        self.code = Some(code.into());
        self
    }

    pub fn with_sql(mut self, sql: &str) -> SqlError {
        if self.sql.is_none() {
            self.sql = Some(sql.to_string());
        }
        self
    }
}

impl fmt::Display for SqlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.code {
            Some(c) => write!(f, "{} (код {})", self.message, c),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for SqlError {}

/// `Result` слоя.
pub type Result<T> = std::result::Result<T, SqlError>;
