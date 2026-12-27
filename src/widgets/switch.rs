//! Двухпозиционный переключатель (`Switch`).
//!
//! Компонент работает как компактный флажок с явным состоянием:
//! `ВКЛ`/`ВЫКЛ`, клавиши и щелчок мышью меняют состояние.
//! Изменение рассылается командой [`cm::SWITCH_CHANGED`].

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};

pub const SWITCH_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

pub struct Switch {
    pub vs: ViewState,
    on: bool,
    label: String,
    on_text: String,
    off_text: String,
}

impl Switch {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Switch { vs, on: false, label: String::new(), on_text: "ВКЛ".into(), off_text: "ВЫКЛ".into() }
    }

    pub fn with_label(mut self, label: &str) -> Self {
        self.label = label.into();
        self
    }

    pub fn with_text(mut self, on: &str, off: &str) -> Self {
        self.on_text = on.into();
        self.off_text = off.into();
        self
    }

    pub fn with_value(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn set_on(&mut self, on: bool) {
        self.on = on;
    }

    pub fn toggle(&mut self, ctx: &mut Ctx) {
        self.change(!self.on, ctx);
    }

    pub fn change(&mut self, on: bool, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        if self.on != on {
            self.on = on;
            ctx.message(cm::SWITCH_CHANGED, Info::Progress { id: self.vs.id, value: if on { 1 } else { 0 } });
        }
    }

    fn text(&self) -> &str {
        if self.on {
            &self.on_text
        } else {
            &self.off_text
        }
    }
}

impl View for Switch {
    fn size_hint(&self) -> Option<Point> {
        let label_width = crate::text::str_width(&self.label);
        let state_width = crate::text::str_width(self.on_text.as_str()).max(crate::text::str_width(self.off_text.as_str()));
        Some(Point::new((label_width + state_width + 4) as i32, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let mut b = DrawBuffer::new(w.max(1));
        let state_attr = if self.vs.is_disabled() {
            dc.color(4)
        } else if self.vs.is_focused() {
            dc.color(2)
        } else {
            dc.color(1)
        };
        b.move_char(0, ' ', state_attr, w.max(1));
        if !self.label.is_empty() {
            b.move_str(0, &self.label, state_attr);
        }
        let label_width = crate::text::str_width(&self.label);
        let state_x = label_width.saturating_add(1);
        let state = self.text();
        b.move_str(state_x, &format!("[{}]", state), state_attr);
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        SWITCH_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() {
            return;
        }
        match ev {
            Event::KeyDown(k) if self.vs.is_focused() => match (k.key, k.mods) {
                (Key::Char(' '), Mods::NONE) | (Key::Enter, Mods::NONE) => {
                    self.toggle(ctx);
                    ev.clear();
                }
                (Key::Left, Mods::NONE) => {
                    self.change(false, ctx);
                    ev.clear();
                }
                (Key::Right, Mods::NONE) => {
                    self.change(true, ctx);
                    ev.clear();
                }
                _ => {}
            },
            Event::MouseDown(m) => {
                let local = self.vs.make_local(m.pos);
                if self.vs.extent().contains(local) {
                    self.toggle(ctx);
                    ev.clear();
                }
            }
            _ => {}
        }
    }

    fn get_data(&self) -> Value {
        Value::U32(u32::from(self.on))
    }

    fn set_data(&mut self, value: &Value) {
        match value {
            Value::U32(v) => self.set_on(*v != 0),
            Value::Int(v) => self.set_on(*v != 0),
            _ => {}
        }
    }

    fn has_data(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_and_reports_once() {
        let mut s = Switch::new(Rect::new(0, 0, 12, 1)).with_label("Сеть");
        let mut ctx = Ctx::new();
        s.toggle(&mut ctx);
        assert!(s.is_on());
        assert_eq!(s.get_data(), Value::U32(1));
        s.toggle(&mut ctx);
        assert!(!s.is_on());
        assert_eq!(s.get_data(), Value::U32(0));
    }

    #[test]
    fn disabled_rejects_changes() {
        let mut s = Switch::new(Rect::new(0, 0, 12, 1));
        s.vs.state |= crate::view::sf::DISABLED;
        let mut ctx = Ctx::new();
        s.toggle(&mut ctx);
        assert!(!s.is_on());
    }
}
