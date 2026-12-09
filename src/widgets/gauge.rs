//! Индикатор уровня (`Gauge`): полоса «термометр» с цветовыми зонами.
//!
//! В отличие от [`crate::ProgressBar`], не для хода задачи, а для
//! отображения метрики (CPU, память, сигнал). Без анимации и без ввода
//! пользователя. Пороги `warn` и `crit` — в процентах заполнения (0–100).

use crate::drawbuf::DrawBuffer;
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{DrawCtx, Value, View, ViewState};

pub const GAUGE_PALETTE: &[u8] = b"\x05\x13\x1c\x1e";

pub struct Gauge {
    pub vs: ViewState,
    min: i64,
    max: i64,
    value: i64,
    /// Порог «предупреждение», %.
    pub warn_pct: u8,
    /// Порог «критично», %.
    pub crit_pct: u8,
    pub show_text: bool,
}

impl Gauge {
    pub fn new(bounds: Rect, min: i64, max: i64) -> Self {
        Gauge { vs: ViewState::new(bounds), min, max: max.max(min), value: min, warn_pct: 70, crit_pct: 90, show_text: true }
    }

    pub fn with_value(mut self, v: i64) -> Self {
        self.value = v.clamp(self.min, self.max);
        self
    }

    pub fn with_thresholds(mut self, warn_pct: u8, crit_pct: u8) -> Self {
        self.warn_pct = warn_pct.min(100);
        self.crit_pct = crit_pct.min(100);
        self
    }

    pub fn set_value(&mut self, v: i64) {
        self.value = v.clamp(self.min, self.max);
    }

    pub fn value(&self) -> i64 {
        self.value
    }

    fn fraction(&self) -> f64 {
        let span = self.max - self.min;
        if span <= 0 {
            return 1.0;
        }
        (self.value - self.min) as f64 / span as f64
    }

    fn percent(&self) -> u8 {
        (self.fraction() * 100.0).floor().clamp(0.0, 100.0) as u8
    }

    fn fill_attr(&self, dc: &mut DrawCtx) -> u64 {
        let p = self.percent();
        if p >= self.crit_pct {
            dc.color(3)
        } else if p >= self.warn_pct {
            dc.color(2)
        } else {
            dc.color(1)
        }
    }
}

impl View for Gauge {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(16, 1))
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
        let empty = dc.color(4);
        let filled = self.fill_attr(dc);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, '░', empty, w);
        let fill_w = ((self.fraction() * w as f64).round() as usize).min(w);
        if fill_w > 0 {
            b.move_char(0, '█', filled, fill_w);
        }
        if self.show_text {
            let t = format!("{}%", self.percent());
            let x = w.saturating_sub(str_width(&t));
            b.move_str_limited(x, &t, empty, w - x);
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        GAUGE_PALETTE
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
    fn percent_and_draw() {
        let g = Gauge::new(Rect::new(0, 0, 20, 1), 0, 100).with_value(85);
        assert_eq!(g.percent(), 85);
        let mut app = Program::new(Box::new(HeadlessBackend::new(30, 8)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(1, 1, 22, 4), "G", 1);
        w.add(g);
        app.insert_window(w);
        app.redraw();
        assert!(app.screen_text().contains('█'));
    }
}
