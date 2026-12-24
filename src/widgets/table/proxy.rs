//! Фильтрация и сортировка строк без перестановки исходной модели.

use std::cell::RefCell;
use std::rc::Rc;

use super::model::sort_indices;
use super::TableModel;

type RowFilter<M> = Box<dyn Fn(&M, usize) -> bool>;

struct State<M> {
    source: M,
    rows: Vec<usize>,
    filter: Option<RowFilter<M>>,
    sort: Option<(usize, bool)>,
    revision: u64,
}

impl<M: TableModel> State<M> {
    fn rebuild(&mut self) {
        self.rows = (0..self.source.row_count()).filter(|&row| self.filter.as_ref().is_none_or(|f| f(&self.source, row))).collect();
        if let Some((col, ascending)) = self.sort {
            if col < self.source.col_count() {
                sort_indices(&mut self.rows, |row| self.source.cell(row, col), ascending);
            } else {
                self.sort = None;
            }
        }
        self.revision = self.revision.wrapping_add(1);
    }
}

/// Общая ручка над моделью и отображением её строк.
///
/// Клон передаётся `Table`, второй экземпляр остаётся приложению. После
/// изменения `revision()` вызовите `Table::refresh()`. Исходные данные
/// не копируются; номера строк действуют до следующего изменения источника.
/// Фильтрация обходит весь источник, сортировка — все принятые строки.
/// При возрастании числа (`f64`) идут перед текстом; текст сравнивается
/// без учёта регистра. При убывании порядок обратный.
pub struct SortFilterModel<M>(Rc<RefCell<State<M>>>);

impl<M> Clone for SortFilterModel<M> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<M: TableModel> SortFilterModel<M> {
    pub fn new(source: M) -> Self {
        let rows = (0..source.row_count()).collect();
        Self(Rc::new(RefCell::new(State { source, rows, filter: None, sort: None, revision: 0 })))
    }

    /// Предикат получает исходную модель и номер её строки.
    pub fn set_filter(&self, filter: impl Fn(&M, usize) -> bool + 'static) {
        let mut state = self.0.borrow_mut();
        state.filter = Some(Box::new(filter));
        state.rebuild();
    }

    pub fn clear_filter(&self) {
        let mut state = self.0.borrow_mut();
        state.filter = None;
        state.rebuild();
    }

    /// Устойчивая сортировка; неверный столбец не меняет текущий порядок.
    pub fn set_sort(&self, col: usize, ascending: bool) -> bool {
        let mut state = self.0.borrow_mut();
        if col >= state.source.col_count() {
            return false;
        }
        state.sort = Some((col, ascending));
        state.rebuild();
        true
    }

    pub fn clear_sort(&self) {
        let mut state = self.0.borrow_mut();
        state.sort = None;
        state.rebuild();
    }

    pub fn map_to_source(&self, row: usize) -> Option<usize> {
        self.0.borrow().rows.get(row).copied()
    }

    /// Обратный поиск за O(число видимых строк).
    pub fn map_from_source(&self, source_row: usize) -> Option<usize> {
        self.0.borrow().rows.iter().position(|&row| row == source_row)
    }

    /// Читать источник. Внутри callback нельзя повторно изменять эту прокси.
    pub fn with_source<R>(&self, read: impl FnOnce(&M) -> R) -> R {
        read(&self.0.borrow().source)
    }

    /// Изменить источник и перестроить отображение строк.
    pub fn update_source<R>(&self, update: impl FnOnce(&mut M) -> R) -> R {
        let mut state = self.0.borrow_mut();
        let result = update(&mut state.source);
        state.rebuild();
        result
    }

    /// Вызывать, если разделяемый источник изменился вне прокси.
    pub fn refresh(&self) {
        self.0.borrow_mut().rebuild();
    }

    pub fn revision(&self) -> u64 {
        self.0.borrow().revision
    }
}

impl<M: TableModel> TableModel for SortFilterModel<M> {
    fn revision(&self) -> u64 {
        SortFilterModel::revision(self)
    }

    fn row_count(&self) -> usize {
        self.0.borrow().rows.len()
    }

    fn col_count(&self) -> usize {
        self.0.borrow().source.col_count()
    }

    fn header(&self, col: usize) -> String {
        self.0.borrow().source.header(col)
    }

    fn cell(&self, row: usize, col: usize) -> String {
        let state = self.0.borrow();
        match state.rows.get(row) {
            Some(&source_row) if source_row < state.source.row_count() && col < state.source.col_count() => state.source.cell(source_row, col),
            _ => String::new(),
        }
    }

    fn editable(&self, row: usize, col: usize) -> bool {
        let state = self.0.borrow();
        state.rows.get(row).is_some_and(|&row| row < state.source.row_count() && col < state.source.col_count() && state.source.editable(row, col))
    }

    fn set_cell(&mut self, row: usize, col: usize, value: &str) -> bool {
        let mut state = self.0.borrow_mut();
        let Some(&source_row) = state.rows.get(row) else { return false };
        if source_row >= state.source.row_count() || col >= state.source.col_count() || !state.source.editable(source_row, col) {
            return false;
        }
        if !state.source.set_cell(source_row, col, value) {
            return false;
        }
        state.rebuild();
        true
    }

    fn checked(&self, row: usize, col: usize) -> Option<bool> {
        let state = self.0.borrow();
        let &row = state.rows.get(row)?;
        if row >= state.source.row_count() || col >= state.source.col_count() {
            return None;
        }
        state.source.checked(row, col)
    }

    fn set_checked(&mut self, row: usize, col: usize, checked: bool) -> bool {
        if !self.editable(row, col) {
            return false;
        }
        let mut state = self.0.borrow_mut();
        let row = state.rows[row];
        if !state.source.set_checked(row, col, checked) {
            return false;
        }
        state.rebuild();
        true
    }

    fn sort(&mut self, col: usize, ascending: bool) -> bool {
        self.set_sort(col, ascending)
    }
}
