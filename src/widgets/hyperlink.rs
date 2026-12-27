//! Однострочная ссылка (`Hyperlink`) без зависимости от браузера.
//!
//! Виджет отображает надпись, поддерживает горячую букву и мышь, а активацию
//! сообщает владельцу командой [`cm::HYPERLINK_ACTIVATED`].

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::{cstr_width, hotkey, same_hotkey, to_upper};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Phase, View, ViewState};

pub const HYPERLINK_PALETTE: &[u8] = b"\x07\x08\x09";

pub struct Hyperlink {
    pub vs: ViewState,
    pub title: String,
    pub url: String,
}

impl Hyperlink {
    pub fn new(bounds: Rect, title: &str, url: &str) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Hyperlink { vs, title: title.into(), url: url.into() }
    }

    pub fn activate(&mut self, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        ctx.message(cm::HYPERLINK_ACTIVATED, Info::Text { id: self.vs.id, text: self.url.clone() });
    }
}

impl View for Hyperlink {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(cstr_width(&self.title) as i32, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let attr = if self.vs.is_disabled() {
            dc.color(3)
        } else if self.vs.is_focused() {
            dc.color(2)
        } else {
            dc.color(1)
        };
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', attr, w);
        b.move_cstr(0, &self.title, crate::color::pair(attr, attr));
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        HYPERLINK_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() {
            return;
        }
        match ev {
            Event::MouseDown(_) => {
                self.activate(ctx);
                ev.clear();
            }
            Event::KeyDown(k) => {
                if k.mods == Mods::NONE && matches!(k.key, Key::Enter | Key::Char(' ')) && self.vs.is_focused() {
                    self.activate(ctx);
                    ev.clear();
                    return;
                }
                let hot = hotkey(&self.title);
                let by_alt = matches!((k.alt_char(), hot), (Some(a), Some(h)) if same_hotkey(a, h));
                let by_letter = ctx.phase == Phase::PostProcess && k.text_char().map(to_upper) == hot;
                if by_alt || by_letter {
                    self.activate(ctx);
                    ev.clear();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_title_and_url() {
        let link = Hyperlink::new(Rect::new(0, 0, 20, 1), "~Документация~", "https://example.com");
        assert_eq!(link.title, "~Документация~");
        assert_eq!(link.url, "https://example.com");
        assert_eq!(link.size_hint(), Some(Point::new(12, 1)));
    }
}
