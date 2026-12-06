//! Дерево с колонками: отрисовка, правка и прокрутка делегируются Table.

use std::cell::{Ref, RefCell};
use std::rc::Rc;

use super::tree_model::{TreeRows, TreeState, TreeTableNode};
use super::{Table, TableModel};
use crate::layout::SizePolicy;
use crate::view::default_handle_event;
use crate::widgets::TreePath;
use crate::{Ctx, DrawCtx, Event, Key, Mods, MouseEvent, Rect, View, ViewId};

/// Иерархическая таблица. Первая колонка — дерево, остальные — данные.
///
/// Настраивайте колонки, цвета и разрешение правки через `table`.
/// Не заменяйте её модель. Первая колонка должна оставаться видимой
/// и выровненной влево. Пути — индексы в исходном дереве, не ID записей.
pub struct TreeTable {
    pub table: Table,
    model: TreeRows,
}

impl TreeTable {
    pub fn new(bounds: Rect, headers: &[&str], roots: Vec<TreeTableNode>, v_scroll: Option<ViewId>, h_scroll: Option<ViewId>) -> Self {
        let headers = if headers.is_empty() { vec![String::new()] } else { headers.iter().map(|s| s.to_string()).collect() };
        let mut state = TreeState { headers, roots, rows: Vec::new(), sort: None, revision: 0 };
        state.rebuild();
        let model = TreeRows(Rc::new(RefCell::new(state)));
        let table = Table::new(bounds, Box::new(model.clone()), v_scroll, h_scroll).frozen(1);
        Self { table, model }
    }

    /// Заимствование нужно освободить перед изменением этого TreeTable.
    pub fn roots(&self) -> Ref<'_, [TreeTableNode]> {
        Ref::map(self.model.0.borrow(), |state| state.roots.as_slice())
    }

    pub fn node(&self, path: &[usize]) -> Option<Ref<'_, TreeTableNode>> {
        Ref::filter_map(self.model.0.borrow(), |state| state.node(path)).ok()
    }

    pub fn row_path(&self, row: usize) -> Option<TreePath> {
        self.model.0.borrow().rows.get(row).cloned()
    }

    pub fn cursor_path(&self) -> Option<TreePath> {
        self.row_path(self.table.cursor().0)
    }

    pub fn select_path(&mut self, path: &[usize]) -> bool {
        if self.table.is_editing() {
            return false;
        }
        let row = self.model.0.borrow().rows.iter().position(|p| p == path);
        if let Some(row) = row {
            let col = self.table.cursor().1;
            self.table.set_cursor(row, col);
            true
        } else {
            false
        }
    }

    fn selected_paths(&self) -> Vec<TreePath> {
        self.table.selected_rows().into_iter().filter_map(|row| self.row_path(row)).collect()
    }

    fn restore(&mut self, cursor: Option<TreePath>, selected: Vec<TreePath>) {
        self.table.refresh();
        self.table.anchor = None;
        let state = self.model.0.borrow();
        let row = cursor.and_then(|path| (1..=path.len()).rev().find_map(|len| state.rows.iter().position(|p| p == &path[..len]))).unwrap_or(0);
        let selected: Vec<_> = selected.iter().filter_map(|path| state.rows.iter().position(|p| p == path)).collect();
        let col = self.table.cursor().1;
        self.table.set_cursor(row, col);
        self.table.select_rows(&selected);
    }

    pub fn set_expanded(&mut self, path: &[usize], expanded: bool) -> bool {
        if self.table.is_editing() {
            return false;
        }
        let cursor = self.cursor_path();
        let selected = self.selected_paths();
        {
            let mut state = self.model.0.borrow_mut();
            let Some(node) = state.node_mut(path) else { return false };
            if node.children.is_empty() || node.expanded == expanded {
                return false;
            }
            node.expanded = expanded;
            state.rebuild();
        }
        self.restore(cursor, selected);
        true
    }

    pub fn sort_by(&mut self, col: usize, ascending: bool) -> bool {
        if col >= self.model.col_count() || self.table.is_editing() {
            return false;
        }
        let cursor = self.cursor_path();
        let selected = self.selected_paths();
        if !self.table.sort_by(col, ascending) {
            return false;
        }
        self.restore(cursor, selected);
        true
    }

    /// Заменить дерево, отменив текущую правку и сбросив курсор/выделение.
    pub fn set_roots(&mut self, roots: Vec<TreeTableNode>) {
        {
            let mut state = self.model.0.borrow_mut();
            state.roots = roots;
            state.rebuild();
        }
        // Сохраняем настройки колонок, но отменяем незавершённую правку.
        self.table.edit = None;
        self.table.vs.state &= !crate::sf::CURSOR_VIS;
        self.table.clear_selection();
        self.table.refresh();
        self.table.set_cursor(0, 0);
    }

    fn tree_key(&mut self, key: Key) -> bool {
        let Some(path) = self.cursor_path() else { return false };
        let (has_children, expanded) = {
            let node = self.node(&path).unwrap();
            (!node.children.is_empty(), node.expanded)
        };
        match key {
            Key::Right if has_children => {
                if expanded {
                    self.table.set_cursor(self.table.cursor().0 + 1, 0);
                } else {
                    self.set_expanded(&path, true);
                }
                true
            }
            Key::Left => {
                if has_children && expanded {
                    self.set_expanded(&path, false);
                } else if path.len() > 1 {
                    self.select_path(&path[..path.len() - 1]);
                }
                true
            }
            _ => false,
        }
    }

    fn click_expansion(&self, mouse: &MouseEvent) -> Option<(TreePath, bool)> {
        let local = self.table.vs.make_local(mouse.pos);
        if mouse.buttons & crate::event::MB_LEFT == 0 || mouse.mods != Mods::NONE || !self.table.vs.extent().contains(local) {
            return None;
        }
        let (row, vis) = self.table.hit(local);
        let (row, vis) = (row?, vis?);
        if self.table.vis_to_col(vis) != 0 {
            return None;
        }
        let path = self.row_path(row)?;
        let node = self.node(&path)?;
        if node.children.is_empty() {
            return None;
        }
        let slot = self.table.layout().into_iter().find(|slot| slot.vis == vis)?;
        let marker = local.x == slot.x + (path.len() as i32 - 1) * 2;
        if !marker && !mouse.double {
            return None;
        }
        // Первый щелчок по маркеру уже переключил узел: второй не отменяет его.
        let expanded = if marker && mouse.double { node.expanded } else { !node.expanded };
        Some((path, expanded))
    }
}

impl View for TreeTable {
    crate::impl_view_basics_field!(table);

    fn size_policy(&self) -> SizePolicy {
        self.table.size_policy()
    }
    fn draw(&self, dc: &mut DrawCtx) {
        self.table.draw(dc);
    }
    fn set_state(&mut self, flag: u16, enable: bool) {
        let cursor = self.cursor_path();
        let selected = self.selected_paths();
        let revision = self.model.0.borrow().revision;
        self.table.set_state(flag, enable);
        if self.model.0.borrow().revision != revision {
            self.restore(cursor, selected);
        }
    }
    fn change_bounds(&mut self, bounds: Rect) {
        self.table.change_bounds(bounds);
    }
    fn has_data(&self) -> bool {
        self.table.has_data()
    }
    fn get_data(&self) -> crate::Value {
        self.table.get_data()
    }
    fn set_data(&mut self, value: &crate::Value) {
        self.table.set_data(value);
    }

    fn handle_event(&mut self, event: &mut Event, ctx: &mut Ctx) {
        let editing = self.table.is_editing();
        let mut mouse_body = false;
        if !editing {
            if let Event::KeyDown(key) = event {
                if self.table.vs.is_focused() && self.table.cursor().1 == 0 && key.mods == Mods::NONE && self.tree_key(key.key) {
                    self.table.anchor = None;
                    event.clear();
                    self.table.sync_scroll(ctx);
                    return;
                }
            }
        }
        if let Event::MouseDown(mouse) = event {
            let local = self.table.vs.make_local(mouse.pos);
            let (row, _) = self.table.hit(local);
            mouse_body = row.is_some();
            if !editing {
                if let Some((path, expanded)) = self.click_expansion(mouse) {
                    default_handle_event(&self.table.vs, event, ctx);
                    self.select_path(&path);
                    self.table.set_cursor(self.table.cursor().0, 0);
                    self.set_expanded(&path, expanded);
                    event.clear();
                    self.table.sync_scroll(ctx);
                    return;
                }
            }
        }
        let cursor = self.cursor_path();
        let selected = self.selected_paths();
        let revision = self.model.0.borrow().revision;
        self.table.handle_event(event, ctx);
        if self.model.0.borrow().revision != revision {
            let cursor = if mouse_body { self.cursor_path() } else { cursor };
            self.restore(cursor, selected);
            self.table.sync_scroll(ctx);
        }
    }
}
