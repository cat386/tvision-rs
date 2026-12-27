//! Поле выбора файла (`FilePickerField`): строка пути и кнопка открытия
//! штатного `FileDialog`.

use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::view::{of, Ctx, DrawCtx, Value, View, ViewState};
use crate::widgets::button::{bf, Button};
use crate::widgets::filedlg::{fd, FileDialog};
use crate::widgets::inputline::InputLine;

pub const FILE_PICKER_PALETTE: &[u8] = b"\x10\x11\x12\x1f";
const TAG_PICK_FILE: u16 = 0x4650;

pub struct FilePickerField {
    pub vs: ViewState,
    input: InputLine,
    button: Button,
    wildcard: String,
}

impl FilePickerField {
    pub fn new(bounds: Rect, wildcard: &str, max_len: usize) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let size = bounds.size();
        let input_width = size.x.saturating_sub(3).max(1);
        let input = InputLine::new(Rect::new(0, 0, input_width, 1), max_len);
        let button = Button::new(Rect::new(input_width, 0, size.x.max(input_width + 3), 1), "…", cm::FILE_OPEN, bf::COMPACT | bf::GRAB_FOCUS);
        FilePickerField { vs, input, button, wildcard: wildcard.into() }
    }

    pub fn with_wildcard(mut self, wildcard: &str) -> Self {
        self.wildcard = wildcard.into();
        self
    }

    pub fn text(&self) -> String {
        self.input.text()
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.set_text(text);
    }

    pub fn clear(&mut self) {
        self.set_text("");
    }

    fn open_dialog(&mut self, ctx: &mut Ctx) {
        let dialog = FileDialog::new(&self.wildcard, "Выбор файла", "~И~мя", fd::OPEN_BUTTON | fd::DRIVE_BUTTON, 1);
        ctx.exec(Box::new(dialog), Some(self.vs.id), TAG_PICK_FILE);
    }

    fn notify(&mut self, ctx: &mut Ctx) {
        ctx.message(cm::FILE_PICKER_CHANGED, Info::Text { id: self.vs.id, text: self.text() });
    }
}

impl View for FilePickerField {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(24, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    fn vs(&self) -> &ViewState {
        &self.vs
    }

    fn vs_mut(&mut self) -> &mut ViewState {
        &mut self.vs
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
            self.input.vs.state |= flag;
            self.button.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
            self.input.vs.state &= !flag;
            self.button.vs.state &= !flag;
        }
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.input.draw(dc);
        let mut sub = dc.sub_root(Rect::new(self.input.vs.size.x, 0, self.vs.size.x, 1), crate::color::palettes::BUTTON);
        self.button.draw(&mut sub);
    }

    fn palette(&self) -> &'static [u8] {
        FILE_PICKER_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        if let Event::KeyDown(k) = ev {
            if k.mods == Mods::NONE && k.key == Key::Enter && self.vs.is_focused() {
                self.open_dialog(ctx);
                ev.clear();
                return;
            }
        }
        if ev.is_mouse() {
            let local = match ev.mouse() {
                Some(m) => self.vs.make_local(m.pos),
                None => return,
            };
            if local.x >= self.input.vs.size.x {
                self.button.handle_event(ev, ctx);
                if ev.is_nothing() {
                    self.open_dialog(ctx);
                }
                ev.clear();
                return;
            }
        }
        self.input.handle_event(ev, ctx);
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if tag != TAG_PICK_FILE || command == cm::CANCEL {
            return;
        }
        if let Some(path) = view.as_any().downcast_ref::<FileDialog>().map(|dialog| dialog.file_name()) {
            self.set_text(&path.display().to_string());
            self.notify(ctx);
        }
    }

    fn change_bounds(&mut self, bounds: Rect) {
        let size = bounds.size();
        self.vs.set_bounds(bounds);
        let input_width = size.x.saturating_sub(3).max(1);
        self.input.change_bounds(Rect::new(bounds.a.x, bounds.a.y, bounds.a.x + input_width, bounds.a.y + 1));
        self.button.change_bounds(Rect::new(bounds.a.x + input_width, bounds.a.y, bounds.b.x, bounds.a.y + 1));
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
    fn text_roundtrips() {
        let mut picker = FilePickerField::new(Rect::new(0, 0, 24, 1), "*", 260);
        picker.set_text("file.txt");
        assert_eq!(picker.text(), "file.txt");
        assert_eq!(picker.get_data(), Value::Str("file.txt".into()));
    }

    #[test]
    fn bounds_resize_parts() {
        let mut picker = FilePickerField::new(Rect::new(0, 0, 24, 1), "*", 260);
        picker.change_bounds(Rect::new(2, 3, 40, 4));
        assert_eq!(picker.input.vs.size.x, 35);
        assert_eq!(picker.button.vs.size.x, 3);
    }
}
