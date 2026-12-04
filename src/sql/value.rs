//! Значения, строки и результаты запросов.

use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

use crate::sql::error::{ErrorKind, SqlError};

/// Значение ячейки или параметра запроса.
#[derive(Clone, Debug, PartialEq)]
pub enum SqlValue {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl SqlValue {
    pub fn is_null(&self) -> bool {
        matches!(self, SqlValue::Null)
    }

    /// Текст для показа; `NULL` — пустая строка, BLOB — `[N байт]`.
    pub fn to_text(&self) -> String {
        match self {
            SqlValue::Null => String::new(),
            SqlValue::Int(n) => n.to_string(),
            SqlValue::Real(x) => x.to_string(),
            SqlValue::Text(s) => s.clone(),
            SqlValue::Blob(b) => format!("[{} байт]", b.len()),
        }
    }

    /// Порядок для сортировки в памяти: `NULL` первым, числа — как числа,
    /// текст — «по-человечески» ([`crate::natural_cmp`]).
    pub fn compare(&self, other: &SqlValue) -> Ordering {
        fn num(v: &SqlValue) -> Option<f64> {
            match v {
                SqlValue::Int(n) => Some(*n as f64),
                SqlValue::Real(x) => Some(*x),
                _ => None,
            }
        }
        match (self, other) {
            (SqlValue::Null, SqlValue::Null) => Ordering::Equal,
            (SqlValue::Null, _) => Ordering::Less,
            (_, SqlValue::Null) => Ordering::Greater,
            (SqlValue::Int(a), SqlValue::Int(b)) => a.cmp(b),
            _ => match (num(self), num(other)) {
                (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                _ => crate::natural_cmp(&self.to_text(), &other.to_text()),
            },
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            SqlValue::Null => "NULL",
            SqlValue::Int(_) => "целое",
            SqlValue::Real(_) => "дробное",
            SqlValue::Text(_) => "текст",
            SqlValue::Blob(_) => "BLOB",
        }
    }
}

impl fmt::Display for SqlValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

// ----------------------------------------------------------------------
// Rust → SqlValue
// ----------------------------------------------------------------------

/// Значение Rust, которое можно передать параметром запроса.
pub trait ToSql {
    fn to_value(&self) -> SqlValue;
}

impl ToSql for SqlValue {
    fn to_value(&self) -> SqlValue {
        self.clone()
    }
}
impl ToSql for i64 {
    fn to_value(&self) -> SqlValue {
        SqlValue::Int(*self)
    }
}
impl ToSql for i32 {
    fn to_value(&self) -> SqlValue {
        SqlValue::Int(*self as i64)
    }
}
impl ToSql for u32 {
    fn to_value(&self) -> SqlValue {
        SqlValue::Int(*self as i64)
    }
}
impl ToSql for f64 {
    fn to_value(&self) -> SqlValue {
        SqlValue::Real(*self)
    }
}
impl ToSql for bool {
    fn to_value(&self) -> SqlValue {
        SqlValue::Int(*self as i64)
    }
}
impl ToSql for str {
    fn to_value(&self) -> SqlValue {
        SqlValue::Text(self.to_string())
    }
}
impl ToSql for String {
    fn to_value(&self) -> SqlValue {
        SqlValue::Text(self.clone())
    }
}
impl ToSql for [u8] {
    fn to_value(&self) -> SqlValue {
        SqlValue::Blob(self.to_vec())
    }
}
impl ToSql for Vec<u8> {
    fn to_value(&self) -> SqlValue {
        SqlValue::Blob(self.clone())
    }
}
impl<T: ToSql> ToSql for Option<T> {
    fn to_value(&self) -> SqlValue {
        self.as_ref().map_or(SqlValue::Null, ToSql::to_value)
    }
}
impl<T: ToSql + ?Sized> ToSql for &T {
    fn to_value(&self) -> SqlValue {
        (**self).to_value()
    }
}

// ----------------------------------------------------------------------
// SqlValue → Rust
// ----------------------------------------------------------------------

/// Тип Rust, в который читается значение столбца. `NULL` читается только
/// в `Option<T>` (или `SqlValue`): пустая строка и «нет значения» — разное.
pub trait FromSql: Sized {
    fn from_value(v: &SqlValue) -> Result<Self, String>;
}

fn mismatch(v: &SqlValue, want: &str) -> String {
    if v.is_null() {
        format!("значение NULL, а ожидается {want} (читайте в Option)")
    } else {
        format!("значение «{}» ({}), а ожидается {want}", v.to_text(), v.type_name())
    }
}

impl FromSql for SqlValue {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        Ok(v.clone())
    }
}
impl FromSql for i64 {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        match v {
            SqlValue::Int(n) => Ok(*n),
            SqlValue::Real(x) if x.fract() == 0.0 && x.abs() < 9.0e15 => Ok(*x as i64),
            SqlValue::Text(s) => s.trim().parse().map_err(|_| mismatch(v, "целое")),
            _ => Err(mismatch(v, "целое")),
        }
    }
}
impl FromSql for i32 {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        i64::from_value(v).and_then(|n| i32::try_from(n).map_err(|_| mismatch(v, "целое i32")))
    }
}
impl FromSql for f64 {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        match v {
            SqlValue::Int(n) => Ok(*n as f64),
            SqlValue::Real(x) => Ok(*x),
            SqlValue::Text(s) => s.trim().parse().map_err(|_| mismatch(v, "дробное")),
            _ => Err(mismatch(v, "дробное")),
        }
    }
}
impl FromSql for bool {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        match v {
            SqlValue::Int(n) => Ok(*n != 0),
            SqlValue::Text(s) if matches!(s.as_str(), "t" | "true" | "1") => Ok(true),
            SqlValue::Text(s) if matches!(s.as_str(), "f" | "false" | "0") => Ok(false),
            _ => Err(mismatch(v, "да/нет")),
        }
    }
}
impl FromSql for String {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        match v {
            SqlValue::Null | SqlValue::Blob(_) => Err(mismatch(v, "текст")),
            _ => Ok(v.to_text()),
        }
    }
}
impl FromSql for Vec<u8> {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        match v {
            SqlValue::Blob(b) => Ok(b.clone()),
            SqlValue::Text(s) => Ok(s.as_bytes().to_vec()),
            _ => Err(mismatch(v, "BLOB")),
        }
    }
}
impl<T: FromSql> FromSql for Option<T> {
    fn from_value(v: &SqlValue) -> Result<Self, String> {
        if v.is_null() {
            Ok(None)
        } else {
            T::from_value(v).map(Some)
        }
    }
}

// ----------------------------------------------------------------------
// Столбцы, строки, результат
// ----------------------------------------------------------------------

/// Описание столбца результата или таблицы.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColumnInfo {
    /// Имя (для результата — алиас `AS`, если он есть).
    pub name: String,
    /// Объявленный тип (`INTEGER`, `TEXT`…); у столбцов результата может
    /// быть пустым.
    pub decl_type: String,
    /// `NOT NULL`.
    pub not_null: bool,
    /// Номер в первичном ключе (1, 2…); 0 — не входит в ключ.
    pub primary_key: u32,
}

impl ColumnInfo {
    pub fn named(name: &str) -> ColumnInfo {
        ColumnInfo { name: name.to_string(), ..ColumnInfo::default() }
    }

    /// Род значений по объявленному типу (правила сродства SQLite).
    pub fn affinity(&self) -> Affinity {
        let t = self.decl_type.to_ascii_uppercase();
        if t.contains("INT") {
            Affinity::Integer
        } else if t.contains("CHAR") || t.contains("CLOB") || t.contains("TEXT") {
            Affinity::Text
        } else if t.contains("BLOB") || t.is_empty() {
            Affinity::Blob
        } else if t.contains("REAL") || t.contains("FLOA") || t.contains("DOUB") {
            Affinity::Real
        } else if t.contains("BOOL") {
            Affinity::Integer
        } else {
            Affinity::Numeric
        }
    }
}

/// Сродство столбца: как разбирать введённый текст.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affinity {
    Integer,
    Real,
    Numeric,
    Text,
    /// Тип не объявлен (или BLOB): значение хранится как введено.
    Blob,
}

/// Номер столбца: число или имя.
pub trait ColumnIndex {
    fn index_in(&self, cols: &[ColumnInfo]) -> Option<usize>;
    fn describe(&self) -> String;
}

impl ColumnIndex for usize {
    fn index_in(&self, cols: &[ColumnInfo]) -> Option<usize> {
        (*self < cols.len()).then_some(*self)
    }
    fn describe(&self) -> String {
        format!("№{self}")
    }
}

impl ColumnIndex for &str {
    fn index_in(&self, cols: &[ColumnInfo]) -> Option<usize> {
        cols.iter().position(|c| c.name == *self).or_else(|| cols.iter().position(|c| c.name.eq_ignore_ascii_case(self)))
    }
    fn describe(&self) -> String {
        format!("«{self}»")
    }
}

/// Строка результата.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    columns: Rc<[ColumnInfo]>,
    values: Vec<SqlValue>,
}

impl Row {
    pub fn new(columns: Rc<[ColumnInfo]>, values: Vec<SqlValue>) -> Row {
        Row { columns, values }
    }

    pub fn columns(&self) -> &[ColumnInfo] {
        &self.columns
    }

    pub fn values(&self) -> &[SqlValue] {
        &self.values
    }

    pub fn into_values(self) -> Vec<SqlValue> {
        self.values
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Значение столбца (`SqlValue::Null`, если такого нет).
    pub fn value(&self, col: impl ColumnIndex) -> &SqlValue {
        const NULL: SqlValue = SqlValue::Null;
        col.index_in(&self.columns).and_then(|i| self.values.get(i)).unwrap_or(&NULL)
    }

    /// Типизированное значение: `row.get::<String>("name")`,
    /// `row.get::<Option<i64>>(2)`.
    pub fn get<T: FromSql>(&self, col: impl ColumnIndex) -> Result<T, SqlError> {
        let Some(i) = col.index_in(&self.columns) else {
            return Err(SqlError::new(ErrorKind::Type { column: col.describe() }, format!("нет столбца {}", col.describe())));
        };
        let name = self.columns[i].name.clone();
        T::from_value(&self.values[i]).map_err(|m| SqlError::new(ErrorKind::Type { column: name.clone() }, format!("столбец «{name}»: {m}")))
    }
}

/// Результат запроса: столбцы и строки.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultSet {
    columns: Rc<[ColumnInfo]>,
    pub rows: Vec<Row>,
    /// Строк было больше, чем разрешал `limit`: показана только часть.
    pub truncated: bool,
}

impl Default for ResultSet {
    fn default() -> Self {
        ResultSet { columns: Rc::from(Vec::new()), rows: Vec::new(), truncated: false }
    }
}

impl ResultSet {
    pub fn new(columns: Vec<ColumnInfo>, rows: Vec<Vec<SqlValue>>, truncated: bool) -> ResultSet {
        let columns: Rc<[ColumnInfo]> = Rc::from(columns);
        let rows = rows.into_iter().map(|v| Row::new(columns.clone(), v)).collect();
        ResultSet { columns, rows, truncated }
    }

    pub fn columns(&self) -> &[ColumnInfo] {
        &self.columns
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Разобрать на части, которые можно переслать между потоками
    /// (`Rc` внутри `Row` — нельзя).
    pub fn into_parts(self) -> ResultParts {
        ResultParts { columns: self.columns.to_vec(), rows: self.rows.into_iter().map(Row::into_values).collect(), truncated: self.truncated }
    }
}

/// [`ResultSet`] без `Rc`: для передачи из фонового потока.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResultParts {
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<Vec<SqlValue>>,
    pub truncated: bool,
}

impl From<ResultParts> for ResultSet {
    fn from(p: ResultParts) -> ResultSet {
        ResultSet::new(p.columns, p.rows, p.truncated)
    }
}
