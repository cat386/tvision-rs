//! Структура `Table`: создание и настройка, методы для программы,
//! геометрия (видимые столбцы, ширины, раскладка на экране).

use std::collections::{BTreeMap, BTreeSet};

use crate::geometry::Rect;
use crate::text::str_width;
use crate::view::{of, ViewId, ViewState};
use crate::widgets::scrolling::keep_visible;

use super::column::{SelectionMode, TableColors, TableColumn};
use super::model::TableModel;

/// Видимый столбец на экране.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slot {
    /// Номер в списке видимых столбцов.
    pub(super) vis: usize,
    pub(super) x: i32,
    /// Видимая ширина (последний столбец может быть обрезан).
    pub(super) w: i32,
    /// Полная ширина столбца.
    pub(super) full: i32,
}

/// Правка ячейки на месте.
pub(super) struct Edit {
    pub(super) row: usize,
    pub(super) col: usize,
    pub(super) text: Vec<char>,
    pub(super) pos: usize,
    pub(super) revision: u64,
    pub(super) widget: Option<Box<dyn crate::view::View>>,
    pub(super) child_grab: Option<ViewId>,
    pub(super) adapter: Option<std::rc::Rc<dyn super::CellValueAdapter>>,
}

/// Перетаскивание границы столбца.
#[derive(Clone, Copy, Debug)]
pub(super) struct Resize {
    pub(super) col: usize,
    pub(super) start_x: i32,
    pub(super) start_w: i32,
}

pub struct Table {
    pub vs: ViewState,
    pub(super) model: Box<dyn TableModel>,
    /// Описания столбцов (по одному на столбец модели).
    pub columns: Vec<TableColumn>,
    pub v_scroll: Option<ViewId>,
    pub h_scroll: Option<ViewId>,

    // --- настройки ---
    pub show_header: bool,
    /// Вертикальные линии между столбцами и линия под заголовками.
    pub show_grid: bool,
    pub show_row_numbers: bool,
    /// Номер первой строки в столбце номеров (обычно 1).
    pub row_number_base: usize,
    /// Сколько первых видимых столбцов закрепить слева.
    pub frozen_cols: usize,
    pub selection_mode: SelectionMode,
    /// Разрешено выделение нескольких строк.
    pub multi_select: bool,
    /// Разрешена правка (если модель её поддерживает).
    pub allow_edit: bool,
    pub allow_sort: bool,
    pub allow_resize: bool,
    pub zebra: bool,
    /// Свои цвета (`None` — по палитре владельца).
    pub colors: Option<TableColors>,

    // --- состояние ---
    pub(super) cur_row: usize,
    /// Курсор: номер в списке видимых столбцов.
    pub(super) cur_vis: usize,
    pub(super) top_row: usize,
    pub(super) row_height: i32,
    pub(super) details_panel: Option<Box<super::details::DetailsFactory>>,
    /// Первый показанный незакреплённый столбец (номер в списке видимых).
    pub(super) left_vis: usize,
    /// Сортировка: (столбец модели, по возрастанию).
    pub(super) sort: Option<(usize, bool)>,
    pub(super) selected: BTreeSet<usize>,
    /// Начало выделения Shift+стрелками.
    pub(super) anchor: Option<usize>,
    pub(super) edit: Option<Edit>,
    pub(super) editor_factories: BTreeMap<usize, super::edit::EditorBinding>,
    pub(super) popup_editors: BTreeMap<usize, super::PopupEditor>,
    pub(super) pending_popup: Option<(usize, usize, u64)>,
    pub(super) resize: Option<Resize>,
    pub(super) last_sent: Option<(usize, usize, usize, usize, i32)>,
    pub(super) last_cursor: (usize, usize),
}

impl Table {
    /// Таблица по модели. `v_scroll`, `h_scroll` — id полос прокрутки
    /// (горизонтальная прокручивает столбцы).
    pub fn new(bounds: Rect, model: Box<dyn TableModel>, v_scroll: Option<ViewId>, h_scroll: Option<ViewId>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let columns = (0..model.col_count()).map(|_| TableColumn::default()).collect();
        Table {
            vs,
            model,
            columns,
            v_scroll,
            h_scroll,
            show_header: true,
            show_grid: true,
            show_row_numbers: false,
            row_number_base: 1,
            frozen_cols: 0,
            selection_mode: SelectionMode::Cell,
            multi_select: false,
            allow_edit: false,
            allow_sort: true,
            allow_resize: true,
            zebra: false,
            colors: None,
            cur_row: 0,
            cur_vis: 0,
            top_row: 0,
            row_height: 1,
            details_panel: None,
            left_vis: 0,
            sort: None,
            selected: BTreeSet::new(),
            anchor: None,
            edit: None,
            editor_factories: BTreeMap::new(),
            popup_editors: BTreeMap::new(),
            pending_popup: None,
            resize: None,
            last_sent: None,
            last_cursor: (0, 0),
        }
    }

    // --- настройка цепочкой вызовов ---

    pub fn with_columns(mut self, cols: Vec<TableColumn>) -> Self {
        self.set_columns(cols);
        self
    }
    pub fn header(mut self, on: bool) -> Self {
        self.show_header = on;
        self
    }
    pub fn grid(mut self, on: bool) -> Self {
        self.show_grid = on;
        self
    }
    pub fn row_numbers(mut self, on: bool) -> Self {
        self.show_row_numbers = on;
        self
    }
    pub fn frozen(mut self, n: usize) -> Self {
        self.frozen_cols = n;
        self
    }
    pub fn selection(mut self, m: SelectionMode) -> Self {
        self.selection_mode = m;
        self
    }
    pub fn multi_select(mut self, on: bool) -> Self {
        self.multi_select = on;
        self
    }
    pub fn editable(mut self, on: bool) -> Self {
        self.allow_edit = on;
        self
    }
    pub fn sortable(mut self, on: bool) -> Self {
        self.allow_sort = on;
        self
    }
    pub fn resizable(mut self, on: bool) -> Self {
        self.allow_resize = on;
        self
    }
    pub fn striped(mut self, on: bool) -> Self {
        self.zebra = on;
        self
    }
    pub fn with_colors(mut self, c: TableColors) -> Self {
        self.colors = Some(c);
        self
    }

    // --- модель и столбцы ---

    pub fn model(&self) -> &dyn TableModel {
        self.model.as_ref()
    }
    pub fn model_mut(&mut self) -> &mut dyn TableModel {
        self.model.as_mut()
    }

    /// Заменить модель (столбцы пересоздаются, курсор — в начало).
    pub fn set_model(&mut self, model: Box<dyn TableModel>) {
        self.model = model;
        self.editor_factories.clear();
        self.popup_editors.clear();
        self.columns = (0..self.model.col_count()).map(|_| TableColumn::default()).collect();
        self.cur_row = 0;
        self.cur_vis = 0;
        self.top_row = 0;
        self.left_vis = 0;
        self.sort = None;
        self.selected.clear();
        self.cancel_cell_edit();
        self.last_sent = None;
    }

    /// Задать описания столбцов. Недостающие дополняются стандартными.
    pub fn set_columns(&mut self, mut cols: Vec<TableColumn>) {
        let n = self.model.col_count();
        cols.resize(n.max(cols.len()), TableColumn::default());
        self.columns = cols;
        self.refresh();
    }

    /// Подобрать ширину столбцов по содержимому первых `sample` строк
    /// (и заголовку), в пределах `min_width..=max_width`.
    pub fn auto_width(&mut self, sample: usize) {
        let rows = self.model.row_count().min(sample);
        for c in 0..self.columns.len() {
            let mut w = str_width(&self.title_of(c)) as i32 + 2;
            for r in 0..rows {
                w = w.max(str_width(&self.model.cell(r, c)) as i32);
            }
            let col = &mut self.columns[c];
            col.width = w.clamp(col.min_width, col.max_width);
        }
    }

    /// После изменения данных модели: поправить курсор и прокрутку.
    pub fn refresh(&mut self) {
        self.pending_popup = None;
        if self.edit.as_ref().is_some_and(|e| e.widget.is_some()) {
            self.cancel_cell_edit();
        }
        let n = self.model.col_count();
        if self.columns.len() < n {
            self.columns.resize(n, TableColumn::default());
        }
        let rows = self.model.row_count();
        self.cur_row = self.cur_row.min(rows.saturating_sub(1));
        self.top_row = self.top_row.min(self.cur_row);
        let nv = self.visible_cols().len();
        self.cur_vis = self.cur_vis.min(nv.saturating_sub(1));
        self.selected.retain(|&r| r < rows);
        self.last_sent = None;
        self.track_cursor();
    }

    // --- курсор и выделение ---

    /// Курсор: (строка, столбец модели).
    pub fn cursor(&self) -> (usize, usize) {
        (self.cur_row, self.vis_to_col(self.cur_vis))
    }

    /// Поставить курсор на ячейку (столбец — номер в модели).
    pub fn set_cursor(&mut self, row: usize, col: usize) {
        if self.cursor() != (row, col) && self.edit.as_ref().is_some_and(|e| e.widget.is_some()) {
            self.cancel_cell_edit();
        }
        self.cur_row = row.min(self.model.row_count().saturating_sub(1));
        if let Some(v) = self.visible_cols().iter().position(|&c| c == col) {
            self.cur_vis = v;
        }
        self.track_cursor();
    }

    /// Выделенные строки (по возрастанию). Без выделения — пусто.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    /// Выделить строки.
    pub fn select_rows(&mut self, rows: &[usize]) {
        let n = self.model.row_count();
        self.selected = rows.iter().copied().filter(|&r| r < n).collect();
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    /// Текущая сортировка: (столбец модели, по возрастанию).
    pub fn sort_state(&self) -> Option<(usize, bool)> {
        self.sort
    }

    /// Отсортировать по столбцу (если модель умеет).
    pub fn sort_by(&mut self, col: usize, ascending: bool) -> bool {
        self.cancel_cell_edit();
        if self.model.sort(col, ascending) {
            self.sort = Some((col, ascending));
            self.selected.clear();
            self.last_sent = None;
            true
        } else {
            false
        }
    }

    /// Идёт ли правка ячейки.
    pub fn is_editing(&self) -> bool {
        self.edit.is_some()
    }

    // --- вспомогательное ---

    pub(super) fn title_of(&self, c: usize) -> String {
        self.columns.get(c).and_then(|x| x.title.clone()).unwrap_or_else(|| self.model.header(c))
    }

    /// Номера видимых столбцов модели.
    pub(super) fn visible_cols(&self) -> Vec<usize> {
        (0..self.model.col_count()).filter(|&c| self.columns.get(c).map(|x| x.visible).unwrap_or(true)).collect()
    }

    pub(super) fn vis_to_col(&self, v: usize) -> usize {
        self.visible_cols().get(v).copied().unwrap_or(0)
    }

    pub(super) fn col_width(&self, c: usize) -> i32 {
        self.columns.get(c).map(|x| x.width).unwrap_or(12).max(1)
    }

    pub(super) fn sep(&self) -> i32 {
        if self.show_grid {
            1
        } else {
            0
        }
    }

    /// Строк заголовка (заголовок + линия под ним).
    pub(super) fn header_rows(&self) -> i32 {
        if !self.show_header {
            0
        } else if self.show_grid {
            2
        } else {
            1
        }
    }

    /// Общая высота записи в экранных строках. Текст с переводами
    /// строк отображается до этой высоты. Редакторы остаются в первой строке.
    pub fn with_row_height(mut self, height: i32) -> Self {
        self.row_height = height.max(1);
        self.refresh();
        self
    }

    pub(super) fn page_rows(&self) -> usize {
        ((self.vs.size.y - self.header_rows()) / self.row_height).max(1) as usize
    }

    pub(super) fn row_y(&self, row: usize) -> Option<i32> {
        let line = i32::try_from(row.checked_sub(self.top_row)?).ok()?;
        let y = line.checked_mul(self.row_height)?.checked_add(self.header_rows())?;
        (y < self.vs.size.y).then_some(y)
    }

    /// Ширина столбца номеров строк (с разделителем).
    pub(super) fn row_num_width(&self) -> i32 {
        if !self.show_row_numbers {
            return 0;
        }
        let last = self.model.row_count() + self.row_number_base;
        last.max(1).to_string().len() as i32 + 1 + self.sep()
    }

    pub(super) fn frozen_count(&self) -> usize {
        self.frozen_cols.min(self.visible_cols().len())
    }

    /// Раскладка видимых столбцов при текущей прокрутке.
    pub(super) fn layout(&self) -> Vec<Slot> {
        let vis = self.visible_cols();
        let width = self.vs.size.x;
        let mut x = self.row_num_width();
        let mut out = Vec::new();
        let frozen = self.frozen_count();
        let order = (0..frozen).chain((frozen + self.left_vis)..vis.len());
        for v in order {
            if x >= width {
                break;
            }
            let full = self.col_width(vis[v]);
            let w = full.min(width - x);
            out.push(Slot { vis: v, x, w, full });
            x += full + self.sep();
        }
        out
    }

    /// Прокрутить так, чтобы курсор был виден.
    pub(super) fn track_cursor(&mut self) {
        self.top_row = keep_visible(self.top_row, self.cur_row, self.page_rows());
        let nv = self.visible_cols().len();
        let frozen = self.frozen_count();
        let scrollable = nv.saturating_sub(frozen);
        self.left_vis = self.left_vis.min(scrollable.saturating_sub(1));
        if self.selection_mode == SelectionMode::Row || self.cur_vis < frozen {
            return;
        }
        let target = self.cur_vis - frozen;
        if target < self.left_vis {
            self.left_vis = target;
        }
        // Сдвигаем вправо, пока столбец курсора не поместится целиком.
        while self.left_vis < target {
            let fits = self.layout().iter().any(|s| s.vis == self.cur_vis && s.w == s.full);
            if fits {
                break;
            }
            self.left_vis += 1;
        }
    }
}

impl Table {
    /// Изменить ширину столбца модели `col` на `d`.
    pub fn resize_column(&mut self, col: usize, d: i32) {
        if let Some(c) = self.columns.get_mut(col) {
            if c.resizable {
                c.width = (c.width + d).clamp(c.min_width, c.max_width);
            }
        }
    }

    /// Текст для копирования: выделенные строки (через табуляцию) или ячейка.
    pub fn copy_text(&self) -> String {
        let vis = self.visible_cols();
        if !self.selected.is_empty() {
            let lines: Vec<String> =
                self.selected.iter().map(|&r| vis.iter().map(|&c| self.model.cell(r, c)).collect::<Vec<_>>().join("\t")).collect();
            return lines.join("\n");
        }
        if self.model.row_count() == 0 || vis.is_empty() {
            return String::new();
        }
        let (r, c) = self.cursor();
        if self.selection_mode == SelectionMode::Row {
            vis.iter().map(|&c| self.model.cell(r, c)).collect::<Vec<_>>().join("\t")
        } else {
            self.model.cell(r, c)
        }
    }
}
