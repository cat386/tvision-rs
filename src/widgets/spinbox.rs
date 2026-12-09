//! Счётчик числа (`SpinBox`): значение и кнопки ▲/▼ на одной строке.
//!
//! В оригинальном Turbo Vision отдельного `TSpinBox` нет — близки
//! [`crate::InputLong`] и ползунок [`crate::Slider`]. Счётчик удобен для
//! небольших диапазонов (размер шрифта, количество копий).
//!
//! Клавиши: ↑/↓ — на шаг, PgUp/PgDn — на «страницу», Home/End — к краям.
//! Мышью: щелчок по ▲ или ▼ справа. При изменении — [`cm::SPINBOX_CHANGED`]
//! (`Info::Progress`). Данные — `Value::Int`.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::{fit_width, str_width};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};
use crate::widgets::Align;

pub const SPINBOX_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

/// Счётчик целого в заданном диапазоне.
pub struct SpinBox {
    pub vs: ViewState,
    min: i64,
    max: i64,
    value: i64,
    pub step: i64,
    pub page: i64,
}

impl SpinBox {
    pub fn new(bounds: Rect, min: i64, max: i64) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let max = max.max(min);
        SpinBox { vs, min, max, value: min, step: 1, page: ((max - min) / 10).max(1) }
    }

    pub fn with_value(mut self, v: i64) -> Self {
        self.value = v.clamp(self.min, self.max);
        self
    }

    pub fn with_step(mut self, step: i64, page: i64) -> Self {
        self.step = step.max(1);
        self.page = page.max(1);
        self
    }

    pub fn value(&self) -> i64 {
        self.value
    }

    pub fn range(&self) -> (i64, i64) {
        (self.min, self.max)
    }

    pub fn set_value(&mut self, v: i64) {
        self.value = v.clamp(self.min, self.max);
    }

    pub fn change(&mut self, v: i64, ctx: &mut Ctx) {
        let old = self.value;
        self.set_value(v);
        if self.value != old {
            ctx.message(cm::SPINBOX_CHANGED, Info::Progress { id: self.vs.id, value: self.value });
        }
    }

    fn arrows_w(&self) -> i32 {
        2
    }

    fn value_w(&self) -> usize {
        let a = str_width(&self.min.to_string());
        let b = str_width(&self.max.to_string());
        a.max(b).max(1)
    }

    fn bump(&mut self, delta: i64, ctx: &mut Ctx) {
        self.change(self.value + delta, ctx);
    }

    fn click_part(&self, x: i32) -> Option<i64> {
        let w = self.vs.size.x;
        if w < 3 {
            return None;
        }
        let ax = w - self.arrows_w();
        if x >= ax {
            if x == ax {
                Some(self.step)
            } else {
                Some(-self.step)
            }
        } else {
            None
        }
    }
}

impl View for SpinBox {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(8, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        if w == 0 {
            return;
        }
        let disabled = self.vs.is_disabled();
        let field = if disabled {
            dc.color(4)
        } else if self.vs.is_focused() {
            dc.color(2)
        } else {
            dc.color(1)
        };
        let arrows = if disabled { field } else { dc.color(3) };
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', field, w);
        let vw = self.value_w();
        let num = fit_width(&self.value.to_string(), vw, Align::Right);
        let num_x = w.saturating_sub(self.arrows_w() as usize + vw + 1).max(0);
        b.move_str(num_x, &num, field);
        let ax = w.saturating_sub(2);
        if w >= 2 {
            b.move_str(ax, "▲", arrows);
        }
        if w >= 1 {
            b.move_str(w - 1, "▼", arrows);
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        SPINBOX_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() || !self.vs.is_focused() {
            return;
        }
        if let Event::KeyDown(k) = ev {
            let step = match (k.key, k.mods) {
                (Key::Up, Mods::NONE) => self.step,
                (Key::Down, Mods::NONE) => -self.step,
                (Key::PgUp, Mods::NONE) => self.page,
                (Key::PgDn, Mods::NONE) => -self.page,
                (Key::Home, Mods::NONE) | (Key::Home, Mods::CTRL) => {
                    self.change(self.min, ctx);
                    ev.clear();
                    return;
                }
                (Key::End, Mods::NONE) | (Key::End, Mods::CTRL) => {
                    self.change(self.max, ctx);
                    ev.clear();
                    return;
                }
                _ => 0,
            };
            if step != 0 {
                self.bump(step, ctx);
                ev.clear();
            }
        }
        if let Event::MouseDown(m) = ev {
            let x = self.vs.make_local(m.pos).x;
            if let Some(d) = self.click_part(x) {
                self.bump(d, ctx);
                ev.clear();
            }
        }
    }

    fn get_data(&self) -> Value {
        Value::Int(self.value)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Int(v) = value {
            self.set_value(*v);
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
    fn steps_and_clamp() {
        let mut s = SpinBox::new(Rect::new(0, 0, 10, 1), 0, 5).with_value(3);
        let mut ctx = Ctx::new();
        s.bump(10, &mut ctx);
        assert_eq!(s.value(), 5);
        s.bump(-10, &mut ctx);
        assert_eq!(s.value(), 0);
    }

    #[test]
    fn draws_arrows() {
        let s = SpinBox::new(Rect::new(0, 0, 12, 1), 1, 99).with_value(42);
        let mut app = Program::new(Box::new(HeadlessBackend::new(40, 10)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(1, 1, 14, 5), "Spin", 0);
        w.add(s);
        app.insert_window(w);
        app.redraw();
        assert!(app.screen_text().contains('▲'));
    }
}