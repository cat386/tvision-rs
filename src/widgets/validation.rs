//! Сводка ошибок валидации (`ValidationSummary`).
//!
//! Показывает список текста ошибок и отправляет индекс выбранного пункта
//! командой [`cm::VALIDATION_SELECTED`] при Enter или двойном щелчке.

use crate::event::{cm, Event, Info};
use crate::geometry::{Point, Rect};
use crate::view::{of, Ctx, DrawCtx, Value, View, ViewState};
use crate::widgets::listbox::ListBox;

pub const VALIDATION_SUMMARY_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

pub struct ValidationSummary {
    pub vs: ViewState,
    list: ListBox,
    errors: Vec<String>,
}

impl ValidationSummary {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let mut list = ListBox::new(Rect::new(0, 0, bounds.size().x, bounds.size().y), 1, None);
        list.vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        ValidationSummary { vs, list, errors: Vec::new() }
    }

    pub fn set_errors(&mut self, errors: Vec<String>) {
        self.errors = errors.clone();
        self.list.set_items(errors);
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn selected(&self) -> Option<usize> {
        (!self.errors.is_empty()).then_some(self.list.focused)
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.list.selected_text()
    }

    pub fn focus_error(&mut self, index: usize) {
        self.list.focus_item(index);
    }

    fn select_current(&mut self, ctx: &mut Ctx) {
        if let Some(index) = self.selected() {
            ctx.message(cm::VALIDATION_SELECTED, Info::Progress { id: self.vs.id, value: index as i64 });
        }
    }
}

impl View for ValidationSummary {
    fn size_hint(&self) -> Option<Point> {
        let width = self.errors.iter().map(|s| crate::text::str_width(s)).max().unwrap_or(20) as i32;
        Some(Point::new(width, self.errors.len().max(3) as i32))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }

    crate::impl_view_basics!();

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        self.list.set_state(flag, enable);
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.list.draw(dc);
    }

    fn palette(&self) -> &'static [u8] {
        VALIDATION_SUMMARY_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        let selected_before = self.list.focused;
        self.list.handle_event(ev, ctx);
        if selected_before != self.list.focused {
            ev.clear();
        }
        if let Event::KeyDown(k) = ev {
            if k.key == crate::event::Key::Enter && k.mods == crate::event::Mods::NONE {
                self.select_current(ctx);
                ev.clear();
                return;
            }
        }
        if let Event::MouseDown(m) = ev {
            if m.double {
                self.select_current(ctx);
                ev.clear();
            }
        }
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.list.change_bounds(bounds);
    }

    fn get_data(&self) -> Value {
        Value::List(self.errors.iter().cloned().map(Value::Str).collect())
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::List(values) = value {
            let errors = values.iter().filter_map(Value::as_str).map(str::to_string).collect();
            self.set_errors(errors);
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
    fn errors_roundtrip_and_select() {
        let mut summary = ValidationSummary::new(Rect::new(0, 0, 40, 8));
        summary.set_errors(vec!["Имя пустое".into(), "Email некорректен".into()]);
        summary.focus_error(1);
        assert_eq!(summary.selected(), Some(1));
        assert_eq!(summary.selected_text(), Some("Email некорректен"));
        assert_eq!(summary.get_data(), Value::List(vec![Value::Str("Имя пустое".into()), Value::Str("Email некорректен".into())]));
    }

    #[test]
    fn empty_summary_has_no_selection() {
        let summary = ValidationSummary::new(Rect::new(0, 0, 40, 8));
        assert_eq!(summary.selected(), None);
        assert_eq!(summary.selected_text(), None);
    }
}
