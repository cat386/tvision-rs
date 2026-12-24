//! Правка ячейки на месте.

use std::rc::Rc;

use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::Rect;
use crate::view::{sf, Ctx, Value, View};
use crate::widgets::{Cluster, InputLine};

use super::column::{CellDisplay, CellEditor, SelectionMode};
use super::grid::{Edit, Table};
use super::TableModel;

/// Converts between model data and the editor's View data.
pub trait CellValueAdapter {
    /// Return None when the cell cannot be edited with this adapter.
    fn load(&self, model: &dyn TableModel, row: usize, col: usize) -> Option<Value>;
    /// Return false to keep the draft open.
    fn store(&self, model: &mut dyn TableModel, row: usize, col: usize, value: &Value) -> bool;
}

/// Constructs a fresh editor for an active cell. Its value is initialized by Table.
pub type CellEditorFactory = dyn Fn(Rect) -> Box<dyn View>;

pub(super) struct EditorBinding {
    pub(super) display: CellDisplay,
    factory: Box<CellEditorFactory>,
    adapter: Rc<dyn CellValueAdapter>,
}

struct TextValue;
impl CellValueAdapter for TextValue {
    fn load(&self, model: &dyn TableModel, row: usize, col: usize) -> Option<Value> {
        Some(Value::Str(model.cell(row, col)))
    }

    fn store(&self, model: &mut dyn TableModel, row: usize, col: usize, value: &Value) -> bool {
        value.as_str().is_some_and(|text| model.set_cell(row, col, text))
    }
}

struct CheckValue;
impl CellValueAdapter for CheckValue {
    fn load(&self, model: &dyn TableModel, row: usize, col: usize) -> Option<Value> {
        model.checked(row, col).map(|checked| Value::U32(u32::from(checked)))
    }

    fn store(&self, model: &mut dyn TableModel, row: usize, col: usize, value: &Value) -> bool {
        matches!(value, Value::U32(bits) if model.set_checked(row, col, bits & 1 != 0))
    }
}

impl CellEditor {
    fn binding(self, display: CellDisplay) -> EditorBinding {
        match self {
            Self::InputLine { max_len } => {
                EditorBinding { display, factory: Box::new(move |bounds| Box::new(InputLine::new(bounds, max_len))), adapter: Rc::new(TextValue) }
            }
            Self::CheckBox => {
                EditorBinding { display, factory: Box::new(|bounds| Box::new(Cluster::check_boxes(bounds, &[""]))), adapter: Rc::new(CheckValue) }
            }
        }
    }
}

impl Table {
    /// Installs an editor factory for a model column. In Always mode the model's
    /// cell text acts as the inactive preview and a click opens the editor.
    /// Custom editors are entered by F2 or mouse and receive their value via the adapter.
    pub fn with_editor_factory(
        mut self,
        col: usize,
        display: CellDisplay,
        factory: impl Fn(Rect) -> Box<dyn View> + 'static,
        adapter: impl CellValueAdapter + 'static,
    ) -> Self {
        self.cancel_cell_edit();
        self.popup_editors.remove(&col);
        self.editor_factories.insert(col, EditorBinding { display, factory: Box::new(factory), adapter: Rc::new(adapter) });
        self
    }

    /// Редактор из нескольких виджетов. Адаптер получает один Value::List
    /// с данными детей Group. Кнопка может применить правку командой
    /// cm::TABLE_APPLY_EDIT. Tab обходит поля, Enter применяет, Esc отменяет.
    pub fn with_cell_group(
        self,
        col: usize,
        display: CellDisplay,
        factory: impl Fn(Rect) -> crate::Group + 'static,
        adapter: impl CellValueAdapter + 'static,
    ) -> Self {
        self.with_editor_factory(col, display, move |bounds| Box::new(factory(bounds)), adapter)
    }

    pub(super) fn has_cell_editor(&self, col: usize) -> bool {
        self.popup_editors.contains_key(&col) || self.editor_factories.contains_key(&col) || self.cell_editor(col).is_some()
    }

    pub(super) fn can_edit(&self) -> bool {
        if !self.allow_edit || self.model.row_count() == 0 || self.visible_cols().is_empty() {
            return false;
        }
        let (r, c) = self.cursor();
        self.model.editable(r, c) && (!matches!(self.cell_editor(c), Some((CellEditor::CheckBox, _))) || self.model.checked(r, c).is_some())
    }

    pub(super) fn cell_editor(&self, col: usize) -> Option<(CellEditor, CellDisplay)> {
        if self.popup_editors.contains_key(&col) || self.editor_factories.contains_key(&col) {
            return None;
        }
        self.columns.get(col)?.cell_editor
    }

    pub(super) fn cell_bounds(&self, row: usize, col: usize) -> Option<Rect> {
        let y = self.row_y(row)?;
        if row >= self.model.row_count() {
            return None;
        }
        let visible = self.visible_cols();
        let slot = self.layout().into_iter().find(|slot| visible[slot.vis] == col)?;
        Some(Rect::new(slot.x, y, slot.x + slot.w, y + 1))
    }

    pub(super) fn start_edit(&mut self, initial: Option<char>) {
        let (row, col) = self.cursor();
        self.track_cursor();
        if self.selection_mode == SelectionMode::Row {
            if let Some(v) = self.visible_cols().iter().position(|&c| c == col) {
                self.cur_vis = v;
            }
        }
        let builtin = self.cell_editor(col).map(|(kind, display)| kind.binding(display));
        let binding = self.editor_factories.get(&col).or(builtin.as_ref());
        let (widget, adapter) = if let Some(binding) = binding {
            let Some(bounds) = self.cell_bounds(row, col) else { return };
            let Some(mut value) = binding.adapter.load(&*self.model, row, col) else { return };
            if let Some(ch) = initial {
                value = Value::Str(ch.to_string());
            }
            let bounds = Rect::from_origin_size(bounds.a + self.vs.origin, bounds.size());
            let mut widget = (binding.factory)(bounds);
            widget.set_data(&value);
            widget.vs_mut().id = self.vs.id;
            widget.set_state(sf::ACTIVE | sf::SELECTED | sf::FOCUSED, true);
            (Some(widget), Some(Rc::clone(&binding.adapter)))
        } else {
            (None, None)
        };
        let text: Vec<char> =
            if widget.is_none() { initial.map_or_else(|| self.model.cell(row, col).chars().collect(), |ch| vec![ch]) } else { Vec::new() };
        let pos = text.len();
        let cursor = widget.as_ref().is_none_or(|widget| widget.vs().get_state(sf::CURSOR_VIS));
        self.edit = Some(Edit { row, col, text, pos, revision: self.model.revision(), widget, adapter, child_grab: None });
        if cursor {
            self.vs.state |= sf::CURSOR_VIS;
        }
        self.place_edit_cursor();
    }

    pub(super) fn cancel_cell_edit(&mut self) {
        self.pending_popup = None;
        self.edit = None;
        self.vs.state &= !sf::CURSOR_VIS;
    }

    pub(super) fn finish_edit(&mut self, commit: bool, ctx: &mut Ctx) -> bool {
        let Some(e) = self.edit.as_ref() else { return true };
        let widget = e.widget.is_some();
        if commit && e.revision != self.model.revision() {
            if widget && ctx.mouse_grabbed_by(self.vs.id) {
                ctx.release_mouse();
            }
            self.cancel_cell_edit();
            self.refresh();
            return false;
        }
        if commit {
            let accepted = if let (Some(editor), Some(adapter)) = (&e.widget, &e.adapter) {
                adapter.store(&mut *self.model, e.row, e.col, &editor.get_data())
            } else {
                self.model.set_cell(e.row, e.col, &e.text.iter().collect::<String>())
            };
            if accepted {
                self.cancel_cell_edit();
                self.refresh();
                ctx.message(cm::TABLE_CELL_EDITED, Info::Id(self.vs.id));
            } else if widget {
                return false;
            }
        }
        if widget && ctx.mouse_grabbed_by(self.vs.id) {
            ctx.release_mouse();
        }
        self.cancel_cell_edit();
        true
    }

    pub(super) fn widget_event(&mut self, event: &mut Event, ctx: &mut Ctx) {
        self.place_edit_cursor();
        if let Some(edit) = &mut self.edit {
            if let Some(widget) = edit.widget.as_mut() {
                if let Some(group) = widget.as_group_mut() {
                    let table_id = self.vs.id;
                    let previous_grab = ctx.mouse_grab;
                    if previous_grab == Some(table_id) && edit.child_grab.is_some() {
                        ctx.mouse_grab = edit.child_grab;
                    }
                    if let Event::MouseDown(mouse) = event {
                        if ctx.mouse_grab.is_none() {
                            let p = group.vs.make_local(mouse.pos);
                            if let Some(i) = group.children.iter().rposition(|child| {
                                let vs = child.vs();
                                vs.is_visible() && vs.is_selectable() && !vs.is_disabled() && vs.bounds().contains(p)
                            }) {
                                group.set_current(Some(i), ctx);
                            }
                        }
                    }
                    group.handle_event(event, ctx);
                    edit.child_grab = ctx.mouse_grab.filter(|id| group.children.iter().any(|child| child.contains_id(*id)));
                    if edit.child_grab.is_some() {
                        ctx.grab_mouse(table_id);
                    }
                } else {
                    widget.handle_event(event, ctx);
                }
            }
        }
        self.place_edit_cursor();
    }

    pub(super) fn toggle_cell_check(&mut self, ctx: &mut Ctx) {
        self.start_edit(None);
        let mut event = Event::KeyDown(crate::event::KeyEvent::new(Key::Char(' '), Mods::NONE));
        self.widget_event(&mut event, ctx);
        self.finish_edit(true, ctx);
    }

    /// Клавиши во время правки. `true` — клавиша обработана.
    pub(super) fn edit_key(&mut self, k: crate::event::KeyEvent, ctx: &mut Ctx) -> bool {
        if self.edit.as_ref().is_some_and(|e| e.widget.is_some()) {
            match k.key {
                Key::Esc => {
                    self.finish_edit(false, ctx);
                }
                Key::Enter if k.mods == Mods::NONE => {
                    self.finish_edit(true, ctx);
                }
                Key::Tab | Key::BackTab => {
                    let backward = k.key == Key::BackTab || k.mods.shift;
                    if let Some(group) = self.edit.as_mut().and_then(|e| e.widget.as_mut()).and_then(|w| w.as_group_mut()) {
                        let eligible = |i: usize| {
                            let vs = group.children[i].vs();
                            vs.is_visible() && vs.is_selectable() && !vs.is_disabled() && !vs.bounds().intersect(&group.vs.extent()).is_empty()
                        };
                        let current = group.current;
                        let next = if backward {
                            (0..current.unwrap_or(group.children.len())).rev().find(|&i| eligible(i))
                        } else {
                            (current.map_or(0, |i| i + 1)..group.children.len()).find(|&i| eligible(i))
                        };
                        if let Some(next) = next {
                            group.set_current(Some(next), ctx);
                            self.place_edit_cursor();
                            return true;
                        }
                    }
                    return !self.finish_edit(true, ctx);
                }
                _ => self.widget_event(&mut Event::KeyDown(k), ctx),
            }
            return true;
        }
        let e = match self.edit.as_mut() {
            Some(e) => e,
            None => return false,
        };
        match (k.key, k.mods.ctrl, k.mods.alt) {
            (Key::Enter, false, false) => {
                self.finish_edit(true, ctx);
            }
            (Key::Esc, _, _) => {
                self.finish_edit(false, ctx);
            }
            (Key::Up, false, false) | (Key::Down, false, false) => {
                self.finish_edit(true, ctx);
                let d = if k.key == Key::Up { -1 } else { 1 };
                self.move_cursor(self.cur_row as i64 + d, self.cur_vis as i64, false);
            }
            (Key::Tab, false, false) | (Key::BackTab, false, false) => {
                // Tab — сохранить и выйти: дальше Tab обработает окно.
                self.finish_edit(true, ctx);
                return false;
            }
            (Key::Left, false, false) => e.pos = e.pos.saturating_sub(1),
            (Key::Right, false, false) => e.pos = (e.pos + 1).min(e.text.len()),
            (Key::Home, false, false) => e.pos = 0,
            (Key::End, false, false) => e.pos = e.text.len(),
            (Key::Backspace, false, false) => {
                if e.pos > 0 {
                    e.pos -= 1;
                    e.text.remove(e.pos);
                }
            }
            (Key::Del, false, false) => {
                if e.pos < e.text.len() {
                    e.text.remove(e.pos);
                }
            }
            (Key::Char(c), true, false) if c.eq_ignore_ascii_case(&'v') => {
                let s = ctx.clipboard.get();
                for ch in s.chars().filter(|c| *c != '\n' && *c != '\r') {
                    e.text.insert(e.pos, ch);
                    e.pos += 1;
                }
            }
            (Key::Ins, false, false) if k.mods.shift => {
                let s = ctx.clipboard.get();
                for ch in s.chars().filter(|c| *c != '\n' && *c != '\r') {
                    e.text.insert(e.pos, ch);
                    e.pos += 1;
                }
            }
            _ => match k.text_char() {
                Some(c) => {
                    e.text.insert(e.pos, c);
                    e.pos += 1;
                }
                None => return true, // прочие сочетания во время правки глотаем
            },
        }
        true
    }
}
