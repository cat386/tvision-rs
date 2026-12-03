//! Ползунок (`Slider`): выбор числа из диапазона перетаскиванием.
//!
//! В оригинальном Turbo Vision ползунка нет — числа вводили в строку ввода
//! с [`crate::RangeValidator`]. Ползунок нагляднее для «громкости»,
//! «яркости», «размера шрифта»: видно и значение, и его место в диапазоне.
//!
//! ```text
//!  ━━━━━━━━━━●─────────  42
//! ```
//!
//! Клавиши (когда ползунок в фокусе): ← ↓ / → ↑ — на шаг, PgUp / PgDn — на
//! «страницу» (по умолчанию десятая часть диапазона), Home / End — к краям.
//! Мышью: щелчок по дорожке ставит значение, ползунок можно тащить, колесо
//! мыши двигает на шаг.
//!
//! При каждом изменении значения владельцу рассылается
//! [`cm::SLIDER_CHANGED`] с `Info::Progress { id, value }`: id ползунка и
//! новое значение. Данные (`get_data`/`set_data`) — `Value::Int`.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};

/// Палитра ползунка (индексы палитры диалога, как у кнопок-переключателей):
/// 1 — дорожка, 2 — дорожка в фокусе, 3 — заполненная часть и бегунок,
/// 4 — запрещённый ползунок.
pub const SLIDER_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

/// Ползунок.
pub struct Slider {
    pub vs: ViewState,
    min: i64,
    max: i64,
    value: i64,
    /// Шаг стрелок и колеса мыши.
    pub step: i64,
    /// Шаг PgUp / PgDn.
    pub page: i64,
    /// Показывать число справа от дорожки.
    pub show_value: bool,
    /// Приписка к числу: `"%"`, `" px"`.
    pub suffix: String,
}

impl Slider {
    /// Ползунок `min..=max` (высота — одна строка), значение — `min`.
    pub fn new(bounds: Rect, min: i64, max: i64) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let max = max.max(min);
        Slider { vs, min, max, value: min, step: 1, page: ((max - min) / 10).max(1), show_value: true, suffix: String::new() }
    }

    /// Начальное значение.
    pub fn with_value(mut self, v: i64) -> Self {
        self.value = v.clamp(self.min, self.max);
        self
    }

    /// Шаги стрелок и PgUp/PgDn.
    pub fn with_step(mut self, step: i64, page: i64) -> Self {
        self.step = step.max(1);
        self.page = page.max(1);
        self
    }

    /// Приписка к числу (`"%"`).
    pub fn with_suffix(mut self, s: &str) -> Self {
        self.suffix = s.into();
        self
    }

    /// Без числа справа (только дорожка).
    pub fn hide_value(mut self) -> Self {
        self.show_value = false;
        self
    }

    pub fn value(&self) -> i64 {
        self.value
    }

    pub fn range(&self) -> (i64, i64) {
        (self.min, self.max)
    }

    /// Установить значение без сообщения (подрезается под диапазон).
    pub fn set_value(&mut self, v: i64) {
        self.value = v.clamp(self.min, self.max);
    }

    /// Изменить значение и, если оно поменялось, сообщить владельцу.
    pub fn change(&mut self, v: i64, ctx: &mut Ctx) {
        let old = self.value;
        self.set_value(v);
        if self.value != old {
            ctx.message(cm::SLIDER_CHANGED, Info::Progress { id: self.vs.id, value: self.value });
        }
    }

    /// Ширина места под число (по самому длинному значению диапазона).
    fn label_width(&self) -> usize {
        if !self.show_value {
            return 0;
        }
        let a = str_width(&format!("{}{}", self.min, self.suffix));
        let b = str_width(&format!("{}{}", self.max, self.suffix));
        a.max(b) + 1
    }

    /// Длина дорожки в клетках.
    fn track_len(&self) -> i32 {
        (self.vs.size.x - self.label_width() as i32).max(1)
    }

    /// Клетка бегунка на дорожке.
    fn thumb_x(&self) -> i32 {
        let span = self.max - self.min;
        let len = self.track_len() - 1;
        if span <= 0 || len <= 0 {
            return 0;
        }
        (((self.value - self.min) as f64 / span as f64) * len as f64).round() as i32
    }

    /// Значение для клетки `x` дорожки (щелчок мышью).
    fn value_at(&self, x: i32) -> i64 {
        let len = self.track_len() - 1;
        if len <= 0 {
            return self.min;
        }
        let x = x.clamp(0, len);
        let v = self.min as f64 + (self.max - self.min) as f64 * x as f64 / len as f64;
        // Привязка к шагу: значения «между шагами» мышью не выбрать.
        let v = v.round() as i64;
        let k = ((v - self.min) as f64 / self.step as f64).round() as i64;
        (self.min + k * self.step).clamp(self.min, self.max)
    }
}

impl View for Slider {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(20, 1))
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
        let track = if disabled {
            dc.color(4)
        } else if self.vs.is_focused() {
            dc.color(2)
        } else {
            dc.color(1)
        };
        let fill = if disabled { track } else { dc.color(3) };
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', track, w);
        let len = self.track_len() as usize;
        let t = self.thumb_x() as usize;
        // Заполненная часть — жирная линия, остальное — тонкая.
        b.move_char(0, '━', fill, t);
        b.move_char(t, '─', track, len.saturating_sub(t));
        b.move_char(t, '●', fill, 1);
        if self.show_value {
            let s = format!("{}{}", self.value, self.suffix);
            let lw = self.label_width();
            // Число прижато вправо.
            let x = w.saturating_sub(str_width(&s));
            if lw > 0 {
                b.move_str_limited(x, &s, track, w - x);
            }
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        SLIDER_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() {
            return;
        }
        let id = self.vs.id;
        match ev {
            Event::MouseDown(m) => {
                let x = self.vs.make_local(m.pos).x;
                if x < self.track_len() {
                    let v = self.value_at(x);
                    self.change(v, ctx);
                    // Дальше — перетаскивание, пока кнопка нажата.
                    ctx.grab_mouse(id);
                }
                ev.clear();
            }
            Event::MouseMove(m) | Event::MouseAuto(m) if ctx.mouse_grabbed_by(id) => {
                let x = self.vs.make_local(m.pos).x;
                let v = self.value_at(x);
                self.change(v, ctx);
                ev.clear();
            }
            Event::MouseUp(_) if ctx.mouse_grabbed_by(id) => {
                ctx.release_mouse();
                ev.clear();
            }
            Event::MouseWheel(m) if self.vs.is_focused() => {
                let v = self.value - self.step * m.wheel.signum() as i64;
                self.change(v, ctx);
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() && k.mods == Mods::NONE => {
                let v = match k.key {
                    Key::Left | Key::Down => self.value - self.step,
                    Key::Right | Key::Up => self.value + self.step,
                    Key::PgDn => self.value - self.page,
                    Key::PgUp => self.value + self.page,
                    Key::Home => self.min,
                    Key::End => self.max,
                    _ => return,
                };
                self.change(v, ctx);
                ev.clear();
            }
            _ => {}
        }
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::Int(self.value)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Int(v) = value {
            self.set_value(*v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KeyEvent, MouseEvent, MB_LEFT};
    use crate::view::sf;

    fn focused(s: Slider) -> Slider {
        let mut s = s;
        s.vs.state |= sf::SELECTED | sf::FOCUSED | sf::ACTIVE;
        s
    }

    fn key(s: &mut Slider, ctx: &mut Ctx, k: Key) {
        let mut ev = Event::KeyDown(KeyEvent::new(k, Mods::NONE));
        s.handle_event(&mut ev, ctx);
    }

    #[test]
    fn keys_clamp_and_notify() {
        let mut ctx = Ctx::new();
        let mut s = focused(Slider::new(Rect::new(0, 0, 25, 1), 0, 100).with_value(50).with_step(5, 20));
        key(&mut s, &mut ctx, Key::Right);
        assert_eq!(s.value(), 55);
        key(&mut s, &mut ctx, Key::PgDn);
        assert_eq!(s.value(), 35);
        key(&mut s, &mut ctx, Key::End);
        assert_eq!(s.value(), 100);
        key(&mut s, &mut ctx, Key::Up);
        assert_eq!(s.value(), 100, "за край не выходит");
        // Три изменения — три сообщения владельцу.
        assert_eq!(ctx.outbox.len(), 3);
        key(&mut s, &mut ctx, Key::Home);
        assert_eq!(s.get_data(), Value::Int(0));
    }

    #[test]
    fn mouse_click_and_draw() {
        let mut ctx = Ctx::new();
        // Ширина 25: число «100%» + пробел = 5 клеток, дорожка — 20 (0..=19).
        let mut s = Slider::new(Rect::new(0, 0, 25, 1), 0, 100).with_suffix("%");
        assert_eq!(s.track_len(), 20);
        let m = MouseEvent { pos: Point::new(19, 0), buttons: MB_LEFT, ..Default::default() };
        s.handle_event(&mut Event::MouseDown(m), &mut ctx);
        assert_eq!(s.value(), 100);
        let m = MouseEvent { pos: Point::new(0, 0), buttons: MB_LEFT, ..Default::default() };
        s.handle_event(&mut Event::MouseMove(m), &mut ctx);
        assert_eq!(s.value(), 0, "перетаскивание");
        s.set_value(50);
        let mut scr = crate::drawbuf::ScreenBuffer::new(25, 1);
        let cmds = crate::view::CommandSet::default();
        {
            let mut dc = DrawCtx::new(&mut scr, crate::color::palettes::APP_COLOR, &cmds);
            let mut sub = dc.sub(s.vs.bounds(), &[]);
            s.draw(&mut sub);
        }
        assert_eq!(scr.line_text(0), "━━━━━━━━━━●─────────  50%");
    }
}
