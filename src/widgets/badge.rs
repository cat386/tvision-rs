//! Компактный цветной индикатор состояния (`Badge`).
//!
//! Используется для статуса, категории или счётчика:
//! `✓ Готово`, `! Предупреждение`, `3 Новое`.

use crate::drawbuf::DrawBuffer;
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{DrawCtx, View, ViewState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    #[default]
    Neutral,
    Success,
    Warning,
    Error,
    Info,
}

pub const BADGE_PALETTE: &[u8] = b"\x06\x07\x08\x09\x0a";

pub struct Badge {
    pub vs: ViewState,
    text: String,
    tone: BadgeTone,
}

impl Badge {
    pub fn new(bounds: Rect, text: &str) -> Self {
        Badge { vs: ViewState::new(bounds), text: text.into(), tone: BadgeTone::Neutral }
    }

    pub fn with_tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.into();
    }

    pub fn tone(&self) -> BadgeTone {
        self.tone
    }

    pub fn set_tone(&mut self, tone: BadgeTone) {
        self.tone = tone;
    }
}

impl View for Badge {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new((str_width(&self.text) + 2) as i32, 1))
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let index = match self.tone {
            BadgeTone::Neutral => 1,
            BadgeTone::Success => 2,
            BadgeTone::Warning => 3,
            BadgeTone::Error => 4,
            BadgeTone::Info => 5,
        };
        let attr = dc.color(index);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', attr, w);
        let text_width = str_width(&self.text);
        let start = w.saturating_sub(text_width + 2) / 2;
        b.move_char(start, '[', attr, 1);
        b.move_str(start + 1, &self.text, attr);
        b.move_char(start.saturating_add(text_width + 1), ']', attr, 1);
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        BADGE_PALETTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_tone() {
        let badge = Badge::new(Rect::new(0, 0, 12, 1), "Готово").with_tone(BadgeTone::Success);
        assert_eq!(badge.text(), "Готово");
        assert_eq!(badge.tone(), BadgeTone::Success);
        assert_eq!(badge.size_hint(), Some(Point::new(8, 1)));
    }

    #[test]
    fn setter_updates_badge() {
        let mut badge = Badge::new(Rect::new(0, 0, 12, 1), "В работе");
        badge.set_text("Ошибка");
        badge.set_tone(BadgeTone::Error);
        assert_eq!(badge.text(), "Ошибка");
        assert_eq!(badge.tone(), BadgeTone::Error);
    }
}
