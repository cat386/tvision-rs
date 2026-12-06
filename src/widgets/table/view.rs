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
                self.on_wheel(m);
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
            Event::Broadcast(m) => self.on_broadcast(m.command, &m.info, ctx),
            _ => {}
        }
        self.place_edit_cursor();
        self.sync_scroll(ctx);
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        // Потеря фокуса заканчивает правку (с сохранением нельзя — нет ctx).
        if flag & sf::FOCUSED != 0 && !enable && self.edit.is_some() {
            if let Some(e) = self.edit.take() {
                let s: String = e.text.iter().collect();
                if self.model.set_cell(e.row, e.col, &s) {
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
