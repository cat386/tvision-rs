//! Оценка звёздами (`Rating`): выбор целого числа от 0 до `max`.
//!
//! ```text
//! ★★★☆☆  3/5
//! ```
//!
//! Клавиши ←/→, цифры 0–9 (в пределах max), щелчок по звезде.
//! Сообщение [`cm::RATING_CHANGED`] (`Info::Progress`). Данные — `Value::Int`.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};

pub const RATING_PALETTE: &[u8] = b"\x06\x07\x1a\x01";

pub struct Rating {
    pub vs: ViewState,
    max: u8,
    value: u8,
}

impl Rating {
    pub fn new(bounds: Rect, max: u8) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let max = max.clamp(1, 10);
        Rating { vs, max, value: 0 }
    }

    pub fn with_value(mut self, v: u8) -> Self {
        self.value = v.min(self.max);
        self
    }

    pub fn value(&self) -> u8 {
        self.value
    }

    pub fn max(&self) -> u8 {
        self.max
    }

    pub fn set_value(&mut self, v: u8) {
        self.value = v.min(self.max);
    }

    fn change(&mut self, v: u8, ctx: &mut Ctx) {
        let v = v.min(self.max);
        if v != self.value {
            self.value = v;
            ctx.message(cm::RATING_CHANGED, Info::Progress { id: self.vs.id, value: v as i64 });
        }
    }

    fn star_at_x(&self, x: i32) -> Option<u8> {
        let mut pos = 0i32;
        for i in 0..self.max {
            let w = str_width("★") as i32;
            if x >= pos && x < pos + w {
                return Some(i + 1);
            }
            pos += w;
        }
        None
    }
}

impl View for Rating {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(12, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let on = dc.color(1);
        let off = dc.color(2);
        let mut b = DrawBuffer::new(w.max(1));
        b.move_char(0, ' ', on, w.max(1));
        for i in 0..self.max as usize {
            let ch = if i < self.value as usize { '★' } else { '☆' };
            let x = i * str_width("★");
            b.move_str(x, &ch.to_string(), if i < self.value as usize { on } else { off });
        }
        let tail = format!("  {}/{}", self.value, self.max);
        let tx = self.max as usize * str_width("★");
        b.move_str(tx, &tail, on);
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        RATING_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() {
            return;
        }
        if let Event::KeyDown(k) = ev {
            if !self.vs.is_focused() {
                return;
            }
            match (k.key, k.mods) {
                (Key::Left, Mods::NONE) => self.change(self.value.saturating_sub(1), ctx),
                (Key::Right, Mods::NONE) => self.change((self.value + 1).min(self.max), ctx),
                (Key::Char(c), Mods::NONE) if c.is_ascii_digit() => {
                    let d = c.to_digit(10).unwrap() as u8;
                    self.change(d.min(self.max), ctx);
                }
                _ => return,
            }
            ev.clear();
        }
        if let Event::MouseDown(m) = ev {
            let local = self.vs.make_local(m.pos);
            if self.vs.extent().contains(local) {
                if let Some(n) = self.star_at_x(local.x) {
                    self.change(n, ctx);
                }
                ev.clear();
            }
        }
    }

    fn get_data(&self) -> Value {
        Value::Int(self.value as i64)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Int(v) = value {
            self.set_value(*v as u8);
        }
    }

    fn has_data(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::HeadlessBackend;
    use crate::program::Program;

    #[test]
    fn keys_and_stars() {
        let mut r = Rating::new(Rect::new(0, 0, 16, 1), 5);
        let mut ctx = Ctx::new();
        r.change(3, &mut ctx);
        assert_eq!(r.value(), 3);
    }

    #[test]
    fn draws() {
        let r = Rating::new(Rect::new(0, 0, 14, 1), 5).with_value(4);
        let mut app = Program::new(Box::new(HeadlessBackend::new(40, 10)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(1, 1, 16, 4), "R", 1);
        w.add(r);
        app.insert_window(w);
        app.redraw();
        assert!(app.screen_text().contains('★'));
    }
}
