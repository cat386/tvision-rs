//! События: мышь, колесо, клавиши, сообщения полос прокрутки;
//! движение курсора и связь с полосами.

use crate::event::{cm, Info, Key, KeyEvent, MouseEvent};
use crate::geometry::Point;
use crate::text::char_width;
use crate::view::Ctx;

use super::column::SelectionMode;
use super::grid::{Resize, Table};

impl Table {
    /// Сообщить полосам прокрутки текущие значения.
    pub(super) fn sync_scroll(&mut self, ctx: &mut Ctx) {
        let rows = self.model.row_count();
        let nv = self.visible_cols().len();
        let scrollable = nv.saturating_sub(self.frozen_count());
        let key = (self.cur_row, rows, self.left_vis, scrollable, self.vs.size.y);
        if self.last_sent != Some(key) {
            self.last_sent = Some(key);
            if let Some(id) = self.v_scroll {
                let page = (self.page_rows() as i32 - 1).max(1);
                ctx.message(
                    cm::SCROLL_BAR_SET,
                    Info::Scroll { id, value: self.cur_row as i32, min: 0, max: rows.saturating_sub(1) as i32, page, arrow: 1 },
                );
            }
            if let Some(id) = self.h_scroll {
                ctx.message(
                    cm::SCROLL_BAR_SET,
                    Info::Scroll { id, value: self.left_vis as i32, min: 0, max: scrollable.saturating_sub(1) as i32, page: 1, arrow: 1 },
                );
            }
        }
        let cur = self.cursor();
        if cur != self.last_cursor {
            self.last_cursor = cur;
            ctx.message(cm::TABLE_CURSOR_MOVED, Info::Id(self.vs.id));
        }
    }

    pub(super) fn move_cursor(&mut self, row: i64, vis: i64, extend: bool) {
        let rows = self.model.row_count();
        let nv = self.visible_cols().len();
        if rows == 0 || nv == 0 {
            return;
        }
        let new_row = row.clamp(0, rows as i64 - 1) as usize;
        if extend && self.multi_select {
            let a = *self.anchor.get_or_insert(self.cur_row);
            self.selected = (a.min(new_row)..=a.max(new_row)).collect();
        } else if !extend {
            self.anchor = None;
        }
        self.cur_row = new_row;
        if self.selection_mode == SelectionMode::Cell {
            self.cur_vis = vis.clamp(0, nv as i64 - 1) as usize;
        }
        self.track_cursor();
    }

    /// Прокрутка столбцов (в режиме строк и для колеса с Shift).
    fn scroll_cols(&mut self, d: i64) {
        let scrollable = self.visible_cols().len().saturating_sub(self.frozen_count());
        self.left_vis = (self.left_vis as i64 + d).clamp(0, scrollable.saturating_sub(1) as i64) as usize;
    }

    /// Ячейка под точкой (локальные координаты): (строка или None для
    /// заголовка, номер видимого столбца или None).
    fn hit(&self, p: Point) -> (Option<usize>, Option<usize>) {
        let slot = self.layout().into_iter().find(|s| p.x >= s.x && p.x < s.x + s.w).map(|s| s.vis);
        let hr = self.header_rows();
        if p.y < hr {
            return (None, slot);
        }
        let row = self.top_row + (p.y - hr) as usize;
        (Some(row), slot)
    }

    /// Граница столбца под точкой заголовка (для изменения ширины).
    fn border_at(&self, x: i32) -> Option<usize> {
        let vis = self.visible_cols();
        self.layout().into_iter().find(|s| x == s.x + s.full || (self.sep() == 0 && x == s.x + s.full - 1)).map(|s| vis[s.vis])
    }

    /// Нажатие кнопки мыши: граница столбца в заголовке, сортировка
    /// щелчком по заголовку, выбор ячейки или строки, двойной щелчок.
    /// `true` — началась протяжка границы столбца, и больше ничего делать
    /// не нужно.
    pub(super) fn on_mouse_down(&mut self, m: &MouseEvent, ctx: &mut Ctx) -> bool {
        let id = self.vs.id;
        let p = self.vs.make_local(m.pos);
        if self.edit.is_some() {
            self.finish_edit(true, ctx);
        }
        // Граница столбца в заголовке — изменение ширины.
        if self.allow_resize && self.show_header && p.y == 0 {
            if let Some(col) = self.border_at(p.x) {
                if self.columns.get(col).map(|c| c.resizable).unwrap_or(false) {
                    self.resize = Some(Resize { col, start_x: p.x, start_w: self.col_width(col) });
                    ctx.grab_mouse(id);
                    return true;
                }
            }
        }
        match self.hit(p) {
            (None, Some(v)) => {
                // Щелчок по заголовку — сортировка.
                let c = self.vis_to_col(v);
                if self.allow_sort && self.columns.get(c).map(|x| x.sortable).unwrap_or(true) {
                    let asc = !matches!(self.sort, Some((sc, true)) if sc == c);
                    self.sort_by(c, asc);
                }
            }
            (Some(r), v) if r < self.model.row_count() => {
                let vis = v.unwrap_or(self.cur_vis) as i64;
                if m.mods.ctrl && self.multi_select {
                    if !self.selected.remove(&r) {
                        self.selected.insert(r);
                    }
                    self.move_cursor(r as i64, vis, false);
                } else {
                    self.move_cursor(r as i64, vis, m.mods.shift);
                    if !m.mods.shift {
                        self.selected.clear();
                    }
                }
                if m.double {
                    if self.can_edit() {
                        self.start_edit(None);
                    } else {
                        ctx.message(cm::LIST_ITEM_SELECTED, Info::Id(id));
                    }
                }
            }
            _ => {}
        }
        false
    }

    /// Протяжка границы столбца: новая ширина по положению мыши `pos`.
    pub(super) fn drag_resize(&mut self, pos: Point) {
        if let Some(r) = self.resize {
            let p = self.vs.make_local(pos);
            let nw = r.start_w + (p.x - r.start_x);
            if let Some(c) = self.columns.get_mut(r.col) {
                c.width = nw.clamp(c.min_width, c.max_width);
            }
        }
    }

    /// Колесо мыши: прокрутка строк (с Shift — столбцов).
    pub(super) fn on_wheel(&mut self, m: &MouseEvent) {
        if m.mods.shift {
            self.scroll_cols(m.wheel as i64);
        } else {
            let d = m.wheel as i64 * 3;
            self.move_cursor(self.cur_row as i64 + d, self.cur_vis as i64, false);
        }
    }

    /// Клавиша вне режима правки. `true` — клавиша поглощена.
    pub(super) fn on_key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> bool {
        let id = self.vs.id;
        let page = self.page_rows() as i64;
        let (r, v) = (self.cur_row as i64, self.cur_vis as i64);
        let rows = self.model.row_count() as i64;
        let nv = self.visible_cols().len() as i64;
        let row_mode = self.selection_mode == SelectionMode::Row;
        let shift = k.mods.shift;
        match (k.key, k.mods.ctrl, k.mods.alt) {
            (Key::Up, false, false) => {
                self.move_cursor(r - 1, v, shift);
                true
            }
            (Key::Down, false, false) => {
                self.move_cursor(r + 1, v, shift);
                true
            }
            (Key::PgUp, false, false) => {
                self.move_cursor(r - page, v, shift);
                true
            }
            (Key::PgDn, false, false) => {
                self.move_cursor(r + page, v, shift);
                true
            }
            (Key::PgUp | Key::Home, true, false) => {
                self.move_cursor(0, v, shift);
                true
            }
            (Key::PgDn | Key::End, true, false) => {
                self.move_cursor(rows - 1, v, shift);
                true
            }
            (Key::Left, false, false) => {
                if row_mode {
                    self.scroll_cols(-1);
                } else {
                    self.move_cursor(r, v - 1, false);
                }
                true
            }
            (Key::Right, false, false) => {
                if row_mode {
                    self.scroll_cols(1);
                } else {
                    self.move_cursor(r, v + 1, false);
                }
                true
            }
            (Key::Home, false, false) => {
                if row_mode {
                    self.left_vis = 0;
                } else {
                    self.move_cursor(r, 0, false);
                }
                true
            }
            (Key::End, false, false) => {
                if row_mode {
                    self.scroll_cols(nv);
                } else {
                    self.move_cursor(r, nv - 1, false);
                }
                true
            }
            (Key::Left | Key::Right, true, false) if self.allow_resize => {
                let c = self.vis_to_col(self.cur_vis);
                self.resize_column(c, if k.key == Key::Left { -1 } else { 1 });
                self.track_cursor();
                true
            }
            (Key::Char(c), true, false) if c.eq_ignore_ascii_case(&'a') && self.multi_select => {
                self.selected = (0..self.model.row_count()).collect();
                true
            }
            (Key::Char(c), true, false) if c.eq_ignore_ascii_case(&'c') => {
                ctx.clipboard.set(&self.copy_text());
                true
            }
            (Key::Ins, true, false) => {
                ctx.clipboard.set(&self.copy_text());
                true
            }
            (Key::F(2), false, false) if self.can_edit() => {
                self.start_edit(None);
                true
            }
            (Key::Enter, false, false) => {
                // Клавиша не поглощается: в диалоге Enter ещё нажмёт
                // кнопку по умолчанию.
                ctx.message(cm::LIST_ITEM_SELECTED, Info::Id(id));
                false
            }
            (Key::Char(' '), false, false) if self.multi_select => {
                let row = self.cur_row;
                if !self.selected.remove(&row) {
                    self.selected.insert(row);
                }
                self.move_cursor(r + 1, v, false);
                true
            }
            _ => match k.text_char() {
                // Буква начинает правку с этой буквы (как в электронных таблицах).
                Some(c) if self.can_edit() && c != ' ' => {
                    self.start_edit(Some(c));
                    true
                }
                _ => false,
            },
        }
    }

    /// Сообщения полос прокрутки: перемещение бегунка и щелчок по полосе.
    pub(super) fn on_broadcast(&mut self, command: u16, info: &Info, ctx: &mut Ctx) {
        let id = self.vs.id;
        match (&command, info) {
            (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.v_scroll => {
                let v = self.cur_vis as i64;
                self.move_cursor((*value).max(0) as i64, v, false);
                self.last_sent = None;
            }
            (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.h_scroll => {
                let scrollable = self.visible_cols().len().saturating_sub(self.frozen_count());
                self.left_vis = ((*value).max(0) as usize).min(scrollable.saturating_sub(1));
                // Курсор ячейки остаётся в видимой части.
                if self.selection_mode == SelectionMode::Cell && self.cur_vis >= self.frozen_count() {
                    let slots = self.layout();
                    if !slots.iter().any(|s| s.vis == self.cur_vis) {
                        if let Some(s) = slots.iter().find(|s| s.vis >= self.frozen_count()) {
                            self.cur_vis = s.vis;
                        }
                    }
                }
            }
            (&cm::SCROLL_BAR_CLICKED, Info::Id(sb)) if (Some(*sb) == self.v_scroll || Some(*sb) == self.h_scroll) && !self.vs.is_selected() => {
                ctx.select(id);
            }
            _ => {}
        }
    }

    /// Курсор терминала — в ячейке правки.
    pub(super) fn place_edit_cursor(&mut self) {
        if let Some(e) = &self.edit {
            let vis = self.visible_cols();
            if let Some(s) = self.layout().into_iter().find(|s| vis[s.vis] == e.col) {
                let start = e.pos.saturating_sub(s.w.max(1) as usize - 1);
                let x: usize = e.text[start..e.pos].iter().map(|c| char_width(*c)).sum();
                let y = self.header_rows() + (e.row as i32 - self.top_row as i32);
                self.vs.set_cursor(s.x + x as i32, y);
            }
        }
    }
}
