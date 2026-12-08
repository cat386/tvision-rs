//! [`SqlQueryModel`] — результат запроса для `Table` (аналог
//! `QSqlQueryModel`): только чтение.

use std::cell::RefCell;
use std::rc::Rc;

use crate::TableModel;

use crate::sql::database::Query;
use crate::sql::error::Result;
use crate::sql::value::{ResultSet, Row, SqlValue};

struct QueryState {
    rs: ResultSet,
    headers: Vec<Option<String>>,
    null_text: String,
    revision: u64,
}

/// Результат запроса как модель таблицы.
///
/// Это «ручка» над общим состоянием: клон отдаётся `Table`
/// (`Box::new(model.clone())`), второй остаётся у окна — через него
/// приложение меняет запрос, а окно по [`revision`](Self::revision)
/// узнаёт, что пора вызвать `Table::refresh`.
#[derive(Clone)]
pub struct SqlQueryModel(Rc<RefCell<QueryState>>);

impl Default for SqlQueryModel {
    fn default() -> Self {
        SqlQueryModel::new()
    }
}

impl SqlQueryModel {
    pub fn new() -> SqlQueryModel {
        SqlQueryModel(Rc::new(RefCell::new(QueryState { rs: ResultSet::default(), headers: Vec::new(), null_text: "·".into(), revision: 0 })))
    }

    /// Выполнить запрос и показать его строки; число строк.
    pub fn set_query(&self, q: Query<'_>) -> Result<usize> {
        let rs = q.fetch_all()?;
        let n = rs.len();
        self.set_result(rs);
        Ok(n)
    }

    /// Показать готовый результат (например, из фонового потока). Свои
    /// заголовки сохраняются, только если столбцы те же.
    pub fn set_result(&self, rs: ResultSet) {
        let mut s = self.0.borrow_mut();
        if s.rs.columns() != rs.columns() {
            s.headers.clear();
        }
        s.rs = rs;
        s.revision += 1;
    }

    /// Убрать строки и столбцы.
    pub fn clear(&self) {
        self.set_result(ResultSet::default());
    }

    /// Свой заголовок столбца (вместо имени столбца результата).
    pub fn set_header(&self, col: usize, title: &str) {
        let mut s = self.0.borrow_mut();
        put_header(&mut s.headers, col, title);
        s.revision += 1;
    }

    /// Как показывать `NULL` (по умолчанию «·»: отличается от пустой строки).
    pub fn set_null_text(&self, t: &str) {
        let mut s = self.0.borrow_mut();
        s.null_text = t.to_string();
        s.revision += 1;
    }

    /// Растёт при каждом изменении данных.
    pub fn revision(&self) -> u64 {
        self.0.borrow().revision
    }

    pub fn len(&self) -> usize {
        self.0.borrow().rs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Строк было больше, чем позволил `limit`.
    pub fn truncated(&self) -> bool {
        self.0.borrow().rs.truncated
    }

    pub fn row(&self, i: usize) -> Option<Row> {
        self.0.borrow().rs.rows.get(i).cloned()
    }

    pub fn value(&self, row: usize, col: usize) -> SqlValue {
        self.0.borrow().rs.rows.get(row).map(|r| r.value(col).clone()).unwrap_or(SqlValue::Null)
    }

    /// Копия всего результата.
    pub fn result(&self) -> ResultSet {
        self.0.borrow().rs.clone()
    }
}

/// Текст значения для ячейки.
/// Свой заголовок столбца `col` (общий для обеих SQL-моделей).
pub(crate) fn put_header(headers: &mut Vec<Option<String>>, col: usize, title: &str) {
    if headers.len() <= col {
        headers.resize(col + 1, None);
    }
    headers[col] = Some(title.to_string());
}

/// Заголовок столбца: свой, если задан, иначе — имя столбца из `name`.
pub(crate) fn header_or(headers: &[Option<String>], col: usize, name: impl FnOnce() -> Option<String>) -> String {
    match headers.get(col) {
        Some(Some(h)) => h.clone(),
        _ => name().unwrap_or_default(),
    }
}

pub(crate) fn show(v: &SqlValue, null_text: &str) -> String {
    match v {
        SqlValue::Null => null_text.to_string(),
        // Перевод строки в ячейке таблицы не нужен.
        SqlValue::Text(s) if s.contains(['\n', '\r', '\t']) => s.replace(['\n', '\r', '\t'], " "),
        _ => v.to_text(),
    }
}

impl TableModel for SqlQueryModel {
    fn row_count(&self) -> usize {
        self.0.borrow().rs.len()
    }

    fn col_count(&self) -> usize {
        self.0.borrow().rs.columns().len()
    }

    fn cell(&self, row: usize, col: usize) -> String {
        let s = self.0.borrow();
        s.rs.rows.get(row).map(|r| show(r.value(col), &s.null_text)).unwrap_or_default()
    }

    fn header(&self, col: usize) -> String {
        let s = self.0.borrow();
        header_or(&s.headers, col, || s.rs.columns().get(col).map(|c| c.name.clone()))
    }

    /// Сортировка загруженных строк в памяти (при `truncated` — только их).
    fn sort(&mut self, col: usize, ascending: bool) -> bool {
        let mut s = self.0.borrow_mut();
        s.rs.rows.sort_by(|a, b| {
            let o = a.value(col).compare(b.value(col));
            if ascending {
                o
            } else {
                o.reverse()
            }
        });
        s.revision += 1;
        true
    }
}
