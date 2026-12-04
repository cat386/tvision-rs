//! [`SqlTableModel`] — одна таблица базы для `Table` с правкой записей по
//! первичному ключу (аналог `QSqlTableModel`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::TableModel;

use crate::sql::database::Database;
use crate::sql::error::{ErrorKind, Result, SqlError};
use crate::sql::query_model::show;
use crate::sql::value::{Affinity, ColumnInfo, Row, SqlValue, ToSql};

/// Когда правки уходят в базу.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditStrategy {
    /// Сразу после правки ячейки (своя транзакция на каждую ячейку).
    OnFieldChange,
    /// Копятся до [`SqlTableModel::submit_all`] («Сохранить»); по умолчанию.
    OnManualSubmit,
}

struct TableState {
    db: Rc<Database>,
    table: String,
    cols: Rc<[ColumnInfo]>,
    /// Столбцы первичного ключа (по порядку в ключе).
    pk: Vec<usize>,
    filter: Option<String>,
    filter_params: Vec<(String, SqlValue)>,
    order: Option<(usize, bool)>,
    limit: Option<usize>,
    truncated: bool,
    rows: Vec<Vec<SqlValue>>,
    /// Правки: строка → (столбец → новое значение).
    dirty: BTreeMap<usize, BTreeMap<usize, SqlValue>>,
    strategy: EditStrategy,
    headers: Vec<Option<String>>,
    null_text: String,
    last_error: Option<SqlError>,
    revision: u64,
}

impl TableState {
    fn current(&self, row: usize, col: usize) -> Option<&SqlValue> {
        self.dirty.get(&row).and_then(|d| d.get(&col)).or_else(|| self.rows.get(row).and_then(|r| r.get(col)))
    }

    fn select_sql(&self) -> String {
        let q = |n: &str| self.db.quote_ident(n);
        let cols: Vec<String> = self.cols.iter().map(|c| q(&c.name)).collect();
        let mut sql = format!("SELECT {} FROM {}", cols.join(", "), q(&self.table));
        if let Some(f) = &self.filter {
            sql.push_str(&format!(" WHERE {f}"));
        }
        match self.order {
            Some((c, asc)) => sql.push_str(&format!(" ORDER BY {} {}", q(&self.cols[c].name), if asc { "ASC" } else { "DESC" })),
            None if !self.pk.is_empty() => {
                let keys: Vec<String> = self.pk.iter().map(|&i| q(&self.cols[i].name)).collect();
                sql.push_str(&format!(" ORDER BY {}", keys.join(", ")));
            }
            None => {}
        }
        sql
    }

    /// Условие «эта строка» по первичному ключу и значения для него.
    /// `NULL` в ключе (SQLite разрешает его в составном ключе без
    /// `NOT NULL`) сравнивается через `IS NULL`: `= NULL` не находит ничего.
    fn pk_where(&self, key: &[SqlValue]) -> (String, Vec<SqlValue>) {
        let mut conds = Vec::new();
        let mut params = Vec::new();
        for (&i, v) in self.pk.iter().zip(key) {
            let name = self.db.quote_ident(&self.cols[i].name);
            if v.is_null() {
                conds.push(format!("{name} IS NULL"));
            } else {
                conds.push(format!("{name} = ?"));
                params.push(v.clone());
            }
        }
        (conds.join(" AND "), params)
    }
}

/// Таблица базы как модель `Table`: чтение с фильтром и сортировкой,
/// правка ячеек, сохранение по первичному ключу в транзакции.
///
/// Как и [`crate::sql::SqlQueryModel`], это «ручка» (`Clone`): клон — в
/// `Table`, клон — у окна или контроллера.
#[derive(Clone)]
pub struct SqlTableModel(Rc<RefCell<TableState>>);

impl SqlTableModel {
    /// Модель таблицы `table`. Столбцы и первичный ключ — из базы; без
    /// первичного ключа модель только читает. Строки читает [`select`](Self::select).
    pub fn new(db: Rc<Database>, table: &str) -> Result<SqlTableModel> {
        let cols = db.columns(table)?;
        let mut pk: Vec<usize> = (0..cols.len()).filter(|&i| cols[i].primary_key > 0).collect();
        pk.sort_by_key(|&i| cols[i].primary_key);
        Ok(SqlTableModel(Rc::new(RefCell::new(TableState {
            db,
            table: table.to_string(),
            cols: Rc::from(cols),
            pk,
            filter: None,
            filter_params: Vec::new(),
            order: None,
            limit: None,
            truncated: false,
            rows: Vec::new(),
            dirty: BTreeMap::new(),
            strategy: EditStrategy::OnManualSubmit,
            headers: Vec::new(),
            null_text: "·".into(),
            last_error: None,
            revision: 0,
        }))))
    }

    pub fn strategy(self, s: EditStrategy) -> Self {
        self.0.borrow_mut().strategy = s;
        self
    }

    /// Условие `WHERE` (без слова WHERE) с параметрами `:имя`; старые
    /// параметры сбрасываются. Действует со следующего [`select`](Self::select).
    pub fn set_filter(&self, clause: &str) -> &Self {
        let mut s = self.0.borrow_mut();
        s.filter = Some(clause.to_string()).filter(|c| !c.trim().is_empty());
        s.filter_params.clear();
        drop(s);
        self
    }

    /// Значение параметра фильтра `:имя`.
    pub fn bind_named<T: ToSql>(&self, name: &str, v: T) -> &Self {
        let name = name.trim_start_matches([':', '@', '$']).to_string();
        let v = v.to_value();
        let mut s = self.0.borrow_mut();
        match s.filter_params.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = v,
            None => s.filter_params.push((name, v)),
        }
        drop(s);
        self
    }

    pub fn clear_filter(&self) {
        self.set_filter("");
    }

    /// Порядок строк (`None` — по первичному ключу).
    pub fn set_sort(&self, sort: Option<(usize, bool)>) {
        self.0.borrow_mut().order = sort;
    }

    /// Читать не больше `n` строк.
    pub fn set_limit(&self, n: Option<usize>) {
        self.0.borrow_mut().limit = n;
    }

    /// Перечитать строки (несохранённые правки отбрасываются); число строк.
    pub fn select(&self) -> Result<usize> {
        let (db, sql, params, limit) = {
            let s = self.0.borrow();
            (s.db.clone(), s.select_sql(), s.filter_params.clone(), s.limit)
        };
        let mut q = db.query(&sql);
        for (k, v) in params {
            q = q.bind_named(&k, v);
        }
        if let Some(n) = limit {
            q = q.limit(n);
        }
        let r = q.fetch_all();
        let mut s = self.0.borrow_mut();
        s.revision += 1;
        match r {
            Ok(rs) => {
                s.truncated = rs.truncated;
                s.rows = rs.rows.into_iter().map(Row::into_values).collect();
                s.dirty.clear();
                s.last_error = None;
                Ok(s.rows.len())
            }
            Err(e) => {
                s.last_error = Some(e.clone());
                Err(e)
            }
        }
    }

    pub fn table_name(&self) -> String {
        self.0.borrow().table.clone()
    }

    pub fn columns(&self) -> Vec<ColumnInfo> {
        self.0.borrow().cols.to_vec()
    }

    /// Номера столбцов первичного ключа.
    pub fn primary_key(&self) -> Vec<usize> {
        self.0.borrow().pk.clone()
    }

    /// Без первичного ключа править нельзя.
    pub fn is_read_only(&self) -> bool {
        self.0.borrow().pk.is_empty()
    }

    pub fn set_header(&self, col: usize, title: &str) {
        let mut s = self.0.borrow_mut();
        if s.headers.len() <= col {
            s.headers.resize(col + 1, None);
        }
        s.headers[col] = Some(title.to_string());
        s.revision += 1;
    }

    pub fn set_null_text(&self, t: &str) {
        let mut s = self.0.borrow_mut();
        s.null_text = t.to_string();
        s.revision += 1;
    }

    pub fn revision(&self) -> u64 {
        self.0.borrow().revision
    }

    pub fn len(&self) -> usize {
        self.0.borrow().rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn truncated(&self) -> bool {
        self.0.borrow().truncated
    }

    /// Строка с учётом несохранённых правок.
    pub fn row(&self, i: usize) -> Option<Row> {
        let s = self.0.borrow();
        let vals = (0..s.cols.len()).map(|c| s.current(i, c).cloned()).collect::<Option<Vec<SqlValue>>>()?;
        Some(Row::new(s.cols.clone(), vals))
    }

    /// Значение с учётом несохранённых правок.
    pub fn value(&self, row: usize, col: usize) -> SqlValue {
        self.0.borrow().current(row, col).cloned().unwrap_or(SqlValue::Null)
    }

    /// Изменить значение (как правка ячейки, но без разбора текста).
    pub fn set_value(&self, row: usize, col: usize, v: SqlValue) -> Result<()> {
        {
            let mut s = self.0.borrow_mut();
            if s.pk.is_empty() {
                return Err(SqlError::usage(format!("у таблицы «{}» нет первичного ключа: правка невозможна", s.table)));
            }
            if s.pk.contains(&col) {
                return Err(SqlError::usage("столбец первичного ключа не правится"));
            }
            let Some(orig) = s.rows.get(row).and_then(|r| r.get(col)).cloned() else {
                return Err(SqlError::usage(format!("нет строки {row} или столбца {col}")));
            };
            let d = s.dirty.entry(row).or_default();
            if orig == v {
                d.remove(&col);
            } else {
                d.insert(col, v);
            }
            if s.dirty.get(&row).is_some_and(BTreeMap::is_empty) {
                s.dirty.remove(&row);
            }
            s.revision += 1;
            if s.strategy == EditStrategy::OnManualSubmit {
                return Ok(());
            }
        }
        // OnFieldChange: сразу в базу; не вышло — правка отменяется.
        if let Err(e) = self.submit_all() {
            let mut s = self.0.borrow_mut();
            if let Some(d) = s.dirty.get_mut(&row) {
                d.remove(&col);
                if d.is_empty() {
                    s.dirty.remove(&row);
                }
            }
            s.revision += 1;
            return Err(e);
        }
        Ok(())
    }

    /// Разобрать введённый текст по типу столбца.
    pub fn parse_input(&self, col: usize, text: &str) -> Result<SqlValue> {
        let s = self.0.borrow();
        let c = s.cols.get(col).ok_or_else(|| SqlError::usage(format!("нет столбца {col}")))?;
        let bad = |what: &str| SqlError::new(ErrorKind::Type { column: c.name.clone() }, format!("«{}»: нужно {what}", c.name));
        let t = text.trim();
        if t.is_empty() && c.affinity() != Affinity::Text {
            return if c.not_null {
                Err(SqlError::new(ErrorKind::Constraint, format!("«{}» нужно заполнить", c.name)))
            } else {
                Ok(SqlValue::Null)
            };
        }
        let as_real = |t: &str| t.replace(',', ".").parse::<f64>().ok();
        Ok(match c.affinity() {
            Affinity::Integer => SqlValue::Int(t.parse().map_err(|_| bad("целое число"))?),
            Affinity::Real => SqlValue::Real(as_real(t).ok_or_else(|| bad("число"))?),
            Affinity::Numeric => match t.parse::<i64>() {
                Ok(n) => SqlValue::Int(n),
                Err(_) => SqlValue::Real(as_real(t).ok_or_else(|| bad("число"))?),
            },
            Affinity::Text => SqlValue::Text(text.to_string()),
            Affinity::Blob => match (t.parse::<i64>(), as_real(t)) {
                (Ok(n), _) => SqlValue::Int(n),
                (_, Some(x)) => SqlValue::Real(x),
                _ => SqlValue::Text(text.to_string()),
            },
        })
    }

    pub fn is_dirty(&self, row: usize, col: usize) -> bool {
        self.0.borrow().dirty.get(&row).is_some_and(|d| d.contains_key(&col))
    }

    /// Есть несохранённые правки.
    pub fn is_dirty_any(&self) -> bool {
        !self.0.borrow().dirty.is_empty()
    }

    /// Сколько строк с несохранёнными правками.
    pub fn dirty_rows(&self) -> usize {
        self.0.borrow().dirty.len()
    }

    /// Ошибка последнего чтения, правки или сохранения.
    pub fn last_error(&self) -> Option<SqlError> {
        self.0.borrow().last_error.clone()
    }

    /// Отбросить все несохранённые правки.
    pub fn revert_all(&self) {
        let mut s = self.0.borrow_mut();
        s.dirty.clear();
        s.last_error = None;
        s.revision += 1;
    }

    /// Отбросить правки одной строки.
    pub fn revert_row(&self, row: usize) {
        let mut s = self.0.borrow_mut();
        s.dirty.remove(&row);
        s.revision += 1;
    }

    /// Сохранить все правки одной транзакцией: для каждой строки
    /// `UPDATE … SET изменённые = ? WHERE ключ = ?`, ровно одна строка.
    /// Ошибка — откат, правки остаются (их можно исправить или отменить).
    /// Возвращает число сохранённых строк.
    pub fn submit_all(&self) -> Result<usize> {
        let (db, updates) = {
            let s = self.0.borrow();
            if s.dirty.is_empty() {
                return Ok(0);
            }
            let mut updates = Vec::new();
            for (&row, cells) in &s.dirty {
                let sets: Vec<String> = cells.keys().map(|&c| format!("{} = ?", s.db.quote_ident(&s.cols[c].name))).collect();
                let key: Vec<SqlValue> = s.pk.iter().map(|&k| s.rows[row][k].clone()).collect();
                let (cond, key_params) = s.pk_where(&key);
                let sql = format!("UPDATE {} SET {} WHERE {}", s.db.quote_ident(&s.table), sets.join(", "), cond);
                let mut params: Vec<SqlValue> = cells.values().cloned().collect();
                params.extend(key_params.iter().cloned());
                // Запрос, которым строка перечитывается после сохранения.
                let cols: Vec<String> = s.cols.iter().map(|c| s.db.quote_ident(&c.name)).collect();
                let reselect = format!("SELECT {} FROM {} WHERE {}", cols.join(", "), s.db.quote_ident(&s.table), cond);
                updates.push((row, sql, params, (reselect, key_params)));
            }
            (s.db.clone(), updates)
        };
        let saved: Result<()> = (|| {
            let tx = db.transaction()?;
            for (row, sql, params, _) in &updates {
                let mut q = db.query(sql);
                for p in params {
                    q = q.bind(p.clone());
                }
                let n = q.exec()?;
                if n != 1 {
                    return Err(SqlError::new(ErrorKind::Conflict, format!("строка {}: запись не найдена — её удалили или изменили ключ", row + 1))
                        .with_sql(sql));
                }
            }
            tx.commit()
        })();
        if let Err(e) = saved {
            let mut s = self.0.borrow_mut();
            s.last_error = Some(e.clone());
            s.revision += 1;
            return Err(e);
        }
        // Перечитать сохранённые строки: значения по умолчанию, триггеры.
        let mut fresh = Vec::new();
        for (row, _, _, (reselect, key)) in &updates {
            let mut q = db.query(reselect);
            for k in key {
                q = q.bind(k.clone());
            }
            if let Ok(Some(r)) = q.fetch_optional() {
                fresh.push((*row, r.into_values()));
            }
        }
        let mut s = self.0.borrow_mut();
        for (row, _, _, _) in &updates {
            if let Some(cells) = s.dirty.remove(row) {
                for (c, v) in cells {
                    s.rows[*row][c] = v;
                }
            }
        }
        for (row, vals) in fresh {
            s.rows[row] = vals;
        }
        s.last_error = None;
        s.revision += 1;
        Ok(updates.len())
    }
}

impl TableModel for SqlTableModel {
    fn row_count(&self) -> usize {
        self.0.borrow().rows.len()
    }

    fn col_count(&self) -> usize {
        self.0.borrow().cols.len()
    }

    fn cell(&self, row: usize, col: usize) -> String {
        let s = self.0.borrow();
        s.current(row, col).map(|v| show(v, &s.null_text)).unwrap_or_default()
    }

    fn header(&self, col: usize) -> String {
        let s = self.0.borrow();
        match s.headers.get(col) {
            Some(Some(h)) => h.clone(),
            _ => s.cols.get(col).map(|c| c.name.clone()).unwrap_or_default(),
        }
    }

    fn editable(&self, _row: usize, col: usize) -> bool {
        let s = self.0.borrow();
        !s.pk.is_empty() && !s.pk.contains(&col)
    }

    /// Правка из таблицы. `false` — значение не принято; причина — в
    /// [`SqlTableModel::last_error`].
    fn set_cell(&mut self, row: usize, col: usize, value: &str) -> bool {
        // NULL показывается как «·»: «·» без изменений — не правка.
        if value == self.0.borrow().null_text && self.value(row, col).is_null() {
            return false;
        }
        let r = self.parse_input(col, value).and_then(|v| self.set_value(row, col, v));
        match r {
            Ok(()) => true,
            Err(e) => {
                let mut s = self.0.borrow_mut();
                s.last_error = Some(e);
                s.revision += 1;
                false
            }
        }
    }

    /// Сортировка — запросом `ORDER BY`. С несохранёнными правками — нет
    /// (номера строк правок разъехались бы).
    fn sort(&mut self, col: usize, ascending: bool) -> bool {
        if self.is_dirty_any() {
            let mut s = self.0.borrow_mut();
            s.last_error = Some(SqlError::usage("сначала сохраните или отмените правки"));
            s.revision += 1;
            return false;
        }
        // Не вышло прочитать — прежний порядок остаётся, иначе следующий
        // select() неожиданно применил бы отвергнутую сортировку.
        let old = self.0.borrow_mut().order.replace((col, ascending));
        if self.select().is_err() {
            self.0.borrow_mut().order = old;
            return false;
        }
        true
    }
}
