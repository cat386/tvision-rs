//! Многострочное поле для диалогов: `Memo` (`TMemo`).

use crate::color::palettes;
use crate::event::Event;
use crate::geometry::Rect;
use crate::view::{Ctx, DrawCtx, Value, View, ViewId};

use super::buffer::Editor;

/// Многострочное поле в диалоге (`TMemo`): данные — весь текст,
/// Tab переключает элементы диалога.
pub struct Memo {
    pub editor: Editor,
}

impl Memo {
    pub fn new(bounds: Rect, h_scroll: Option<ViewId>, v_scroll: Option<ViewId>) -> Self {
        let mut editor = Editor::new(bounds, h_scroll, v_scroll, None);
        editor.palette = palettes::MEMO;
        editor.vs.grow_mode = 0;
        Memo { editor }
    }
}

impl View for Memo {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics_field!(editor);

    fn draw(&self, dc: &mut DrawCtx) {
        self.editor.draw_editor(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.editor.palette
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.editor.handle_editor_event(ev, ctx, true);
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        self.editor.editor_exec_result(tag, command, view, ctx);
    }

    fn update_commands(&self, ctx: &mut Ctx) {
        self.editor.editor_update_commands(ctx);
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::Str(self.editor.text())
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Str(s) = value {
            self.editor.set_text(s);
        }
    }
}
