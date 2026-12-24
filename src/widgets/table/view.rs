//! `impl View for Table`: обработка событий и состояние.

use crate::event::Event;
use crate::geometry::Rect;
use crate::view::{default_handle_event, sf, Ctx, DrawCtx, Value, View};

use super::grid::Table;

impl View for Table {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        self.draw_table(dc);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let id = self.vs.id;
        let focused = self.vs.is_focused();
        let widget = self.edit.as_ref().and_then(|e| e.widget.as_ref()).is_some();
        let widget_mouse = widget
            && match ev {
                Event::MouseDown(m) => {
                    self.edit.as_ref().and_then(|e| self.cell_bounds(e.row, e.col)).is_some_and(|bounds| bounds.contains(self.vs.make_local(m.pos)))
                }
                Event::MouseMove(_) | Event::MouseAuto(_) | Event::MouseUp(_) => ctx.mouse_grabbed_by(id),
                _ => false,
            };
        if widget_mouse {
            self.widget_event(ev, ctx);
            ev.clear();
            return;
        }
        match ev {
            Event::MouseDown(m) => {
                let resizing = self.on_mouse_down(m, ctx);
                ev.clear();
                if resizing {
                    return;
                }
            }
            Event::MouseMove(m) | Event::MouseAuto(m) if ctx.mouse_grabbed_by(id) => {
                self.drag_resize(m.pos);
                ev.clear();
            }
            Event::MouseUp(_) if ctx.mouse_grabbed_by(id) => {
                self.resize = None;
                ctx.release_mouse();
                ev.clear();
            }
            Event::MouseWheel(m) => {
                if !widget || self.finish_edit(true, ctx) {
                    self.on_wheel(m);
                }
                ev.clear();
            }
            Event::Paste(_) if focused && (widget || self.has_cell_editor(self.cursor().1)) => {
                if !widget && self.can_edit() && matches!(self.cell_editor(self.cursor().1), Some((super::CellEditor::InputLine { .. }, _))) {
                    self.start_edit(None);
                    if let Some(w) = self.edit.as_mut().and_then(|e| e.widget.as_mut()) {
                        w.set_data(&Value::Str(String::new()));
                    }
                }
                self.widget_event(ev, ctx);
                ev.clear();
            }
            Event::Paste(text) if focused => {
                let chars: Vec<char> = text.chars().filter(|c| !c.is_control()).collect();
                if !chars.is_empty() {
                    if self.edit.is_none() && self.can_edit() {
                        self.start_edit(None);
                        let edit = self.edit.as_mut().unwrap();
                        edit.text.clear();
                        edit.pos = 0;
                    }
                    if let Some(edit) = self.edit.as_mut() {
                        let count = chars.len();
                        edit.text.splice(edit.pos..edit.pos, chars);
                        edit.pos += count;
                    }
                }
                ev.clear();
            }
            Event::KeyDown(k) if focused => {
                let k = *k;
                if k.key == crate::event::Key::F(4) && k.mods == crate::event::Mods::NONE && self.details_panel.is_some() {
                    self.open_details(ctx);
                    ev.clear();
                    return;
                }
                if self.edit.is_some() {
                    // Идёт правка ячейки: клавиши — строке правки.
                    if self.edit_key(k, ctx) {
                        ev.clear();
                    }
                    self.sync_scroll(ctx);
                    return;
                }
                if self.on_key(k, ctx) {
                    ev.clear();
                }
            }
            Event::Command(m)
                if focused
                    && m.command == crate::event::cm::TABLE_APPLY_EDIT
                    && matches!(&m.info, crate::event::Info::Id(id) if self.edit.as_ref()
                    .and_then(|edit| edit.widget.as_ref())
                    .and_then(|widget| widget.as_group())
                    .is_some_and(|group| group.children.iter().any(|child| child.contains_id(*id)))) =>
            {
                self.finish_edit(true, ctx);
                ev.clear();
            }
            Event::Broadcast(m) => {
                let own_scroll = matches!(&m.info, crate::event::Info::Scroll { id, .. } if Some(*id)==self.v_scroll || Some(*id)==self.h_scroll);
                if !widget || m.command != crate::event::cm::SCROLL_BAR_CHANGED || !own_scroll || self.finish_edit(true, ctx) {
                    self.on_broadcast(m.command, &m.info, ctx);
                } else {
                    self.last_sent = None;
                }
            }
            _ => {}
        }
        self.place_edit_cursor();
        self.sync_scroll(ctx);
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        self.popup_result(tag, command, view.as_ref(), ctx);
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        // Потеря фокуса заканчивает правку (с сохранением нельзя — нет ctx).
        if flag & sf::FOCUSED != 0 && !enable && self.edit.is_some() {
            if self.edit.as_ref().is_some_and(|e| e.widget.is_some()) {
                // Принудительная смена фокуса не имеет Ctx для подтверждения.
                self.cancel_cell_edit();
                return;
            }
            if let Some(e) = self.edit.take() {
                let s: String = e.text.iter().collect();
                if e.revision == self.model.revision() && self.model.set_cell(e.row, e.col, &s) {
                    self.refresh();
                }
            }
            self.vs.state &= !sf::CURSOR_VIS;
        }
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.last_sent = None;
        self.track_cursor();
        self.place_edit_cursor();
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        use crate::event::cm;
        if command == cm::CANCEL || !self.edit.as_ref().is_some_and(|e| e.widget.is_some()) {
            return true;
        }
        self.finish_edit(true, ctx)
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::Int(self.cur_row as i64)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Int(r) = value {
            let c = self.cursor().1;
            self.set_cursor((*r).max(0) as usize, c);
        }
    }
}
