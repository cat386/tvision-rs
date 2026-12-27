//! Строка поиска (`SearchField`) с подсказкой и отправкой запроса Enter.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::view::{of, Ctx, DrawCtx, Value, View, ViewState};
use crate::widgets::inputline::InputLine;

pub const SEARCH_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

pub struct SearchField {
    pub vs: ViewState,
    input: InputLine,
    placeholder: String,
}

impl SearchField {
    pub fn new(bounds: Rect, max_len: usize) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let mut input = InputLine::new(bounds, max_len);
        input.vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        SearchField { vs, input, placeholder: String::new() }
    }

    pub fn with_placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    pub fn set_placeholder(&mut self, placeholder: &str) {
        self.placeholder = placeholder.into();
    }

    pub fn text(&self) -> String {
        self.input.text()
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.set_text(text);
    }

    pub fn clear(&mut self) {
        self.input.set_text("");
    }

    fn submit(&mut self, ctx: &mut Ctx) {
        ctx.message(cm::SEARCH_CHANGED, Info::Text { id: self.vs.id, text: self.text() });
    }

    fn clear_and_notify(&mut self, ctx: &mut Ctx) {
        self.clear();
        ctx.message(cm::SEARCH_CHANGED, Info::Text { id: self.vs.id, text: String::new() });
    }
}

impl View for SearchField {
    fn size_hint(&self) -> Option<Point> {
        let hint = crate::text::str_width(&self.placeholder).max(20) as i32;
        Some(Point::new(hint, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        self.input.set_state(flag, enable);
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.input.draw(dc);
        if self.text().is_empty() && !self.vs.is_focused() && !self.placeholder.is_empty() {
            let width = self.vs.size.x.max(0) as usize;
            let mut b = DrawBuffer::new(width.max(1));
            b.move_char(0, ' ', dc.color(4), width.max(1));
            b.move_str_limited(1, &self.placeholder, dc.color(4), width.saturating_sub(1));
            dc.write_line(0, 0, self.vs.size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        SEARCH_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        if let Event::KeyDown(k) = ev {
            if k.mods == Mods::NONE && self.vs.is_focused() {
                match k.key {
                    Key::Enter => {
                        self.submit(ctx);
                        ev.clear();
                        return;
                    }
                    Key::Esc => {
                        self.clear_and_notify(ctx);
                        ev.clear();
                        return;
                    }
                    _ => {}
                }
            }
            if k.mods.ctrl && matches!(k.key, Key::Char(c) if c.eq_ignore_ascii_case(&'l')) && self.vs.is_focused() {
                self.clear_and_notify(ctx);
                ev.clear();
                return;
            }
        }
        self.input.handle_event(ev, ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.input.change_bounds(bounds);
    }

    fn get_data(&self) -> Value {
        Value::Str(self.text())
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Str(text) = value {
            self.set_text(text);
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
    fn text_placeholder_and_clear() {
        let mut field = SearchField::new(Rect::new(0, 0, 30, 1), 100).with_placeholder("Поиск");
        assert_eq!(field.placeholder(), "Поиск");
        field.set_text("rust");
        assert_eq!(field.text(), "rust");
        field.clear();
        assert_eq!(field.text(), "");
    }

    #[test]
    fn submit_and_clear_notify() {
        let mut field = SearchField::new(Rect::new(0, 0, 30, 1), 100);
        field.set_text("query");
        let mut ctx = Ctx::new();
        field.submit(&mut ctx);
        field.clear_and_notify(&mut ctx);
        assert_eq!(field.text(), "");
    }
}
