//! Выбор монохромного атрибута (`TMonoSelector` в magiblot/tvision).
//!
//! Сетка 4×4 показывает типичные пары «текст/фон» в оттенках серого
//! (байты BIOS). Используется при настройке палитры `APP_MONOCHROME` и
//! в диалоге [`MonoColorDialog`].
//!
//! При смене выбора владельцу уходит [`cm::MONO_COLOR_CHANGED`] с
//! [`Info::Progress`]: id и байт атрибута.

use crate::color::Attr;
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::Rect;
use crate::locale::tr;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewId, ViewState};
use crate::widgets::button::{bf, Button};
use crate::widgets::colorsel::ColorDisplay;
use crate::widgets::dialog::Dialog;
use crate::widgets::statictext::Label;

/// Палитра представления: обычная, в фокусе, выбранная клетка, выключено.
pub const MONO_SELECTOR_PALETTE: &[u8] = b"\x38\x39\x3a\x3b";

/// Допустимые монохромные атрибуты BIOS (4×4, по строкам).
pub const MONO_ATTRS: [u8; 16] = [0x00, 0x07, 0x08, 0x0F, 0x70, 0x77, 0x78, 0x7F, 0x01, 0x17, 0x18, 0x1F, 0x71, 0x72, 0x73, 0x74];

const GRID_W: u8 = 4;
const CELL_W: usize = 3;

/// Индекс в [`MONO_ATTRS`] для байта `attr`, иначе `0`.
pub fn mono_index_for(attr: u8) -> u8 {
    MONO_ATTRS.iter().position(|&a| a == attr).unwrap_or(0) as u8
}

pub fn mono_attr_at(index: u8) -> u8 {
    MONO_ATTRS.get(index as usize).copied().unwrap_or(MONO_ATTRS[0])
}

/// Тексты диалога (ключи для [`tr`]).
pub struct MonoColorText;
impl MonoColorText {
    pub const TITLE: &'static str = "Monochrome color";
    pub const LABEL: &'static str = "~C~olor";
    pub const SAMPLE: &'static str = "Sample";
    pub const OK: &'static str = "O~K~";
    pub const CANCEL: &'static str = "Cancel";
}

/// Сетка монохромных атрибутов (`TMonoSelector`).
pub struct MonoColorSelector {
    pub vs: ViewState,
    /// Индекс в [`MONO_ATTRS`], 0–15.
    pub index: u8,
}

impl MonoColorSelector {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK | of::FRAMED;
        MonoColorSelector { vs, index: 0 }
    }

    /// Начальный байт атрибута.
    pub fn with_attr(mut self, attr: u8) -> Self {
        self.index = mono_index_for(attr);
        self
    }

    pub fn attr(&self) -> u8 {
        mono_attr_at(self.index)
    }

    pub fn set_attr(&mut self, attr: u8) {
        self.index = mono_index_for(attr);
    }

    fn notify(&self, ctx: &mut Ctx) {
        ctx.message(cm::MONO_COLOR_CHANGED, Info::Progress { id: self.vs.id, value: self.attr() as i64 });
    }

    fn move_index(&mut self, next: u8, ctx: &mut Ctx) {
        let old = self.index;
        self.index = next.min(15);
        if self.index != old {
            self.notify(ctx);
        }
    }
}

impl View for MonoColorSelector {
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        for row in 0..4i32 {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', dc.color(1), w);
            for col in 0..4usize {
                let idx = (row * 4 + col as i32) as u8;
                let x = col * CELL_W;
                let a = mono_attr_at(idx) as Attr;
                b.move_char(x, '█', a, CELL_W);
                if idx == self.index {
                    b.put_char(x + 1, '◘');
                    b.put_attribute(x + 1, a);
                }
            }
            dc.write_line(0, row, self.vs.size.x, 1, &b);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        match ev {
            Event::MouseDown(_) | Event::MouseMove(_) if matches!(ev, Event::MouseDown(_)) || ctx.mouse_grabbed_by(self.vs.id) => {
                let p = self.vs.make_local(ev.mouse().unwrap().pos);
                if self.vs.extent().contains(p) {
                    let col = (p.x / CELL_W as i32).clamp(0, 3) as u8;
                    let row = p.y.clamp(0, 3) as u8;
                    self.move_index(row * GRID_W + col, ctx);
                }
                if matches!(ev, Event::MouseDown(_)) {
                    ctx.grab_mouse(self.vs.id);
                }
                ev.clear();
            }
            Event::MouseUp(_) if ctx.mouse_grabbed_by(self.vs.id) => {
                ctx.release_mouse();
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() && k.mods == Mods::NONE => {
                let i = self.index;
                let next = match k.key {
                    Key::Left if !i.is_multiple_of(GRID_W) => i - 1,
                    Key::Left => i + GRID_W - 1,
                    Key::Right if i % GRID_W < GRID_W - 1 => i + 1,
                    Key::Right => i - GRID_W + 1,
                    Key::Up if i >= GRID_W => i - GRID_W,
                    Key::Up => i + 12,
                    Key::Down if i < 12 => i + GRID_W,
                    Key::Down => i - 12,
                    _ => return,
                };
                self.move_index(next, ctx);
                ev.clear();
            }
            _ => {}
        }
    }

    fn palette(&self) -> &'static [u8] {
        MONO_SELECTOR_PALETTE
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::U32(self.attr() as u32)
    }

    fn set_data(&mut self, value: &Value) {
        if let Some(v) = value.as_u32() {
            self.set_attr(v.min(255) as u8);
        }
    }
}

/// Диалог выбора монохромного атрибута.
pub struct MonoColorDialog {
    pub dlg: Dialog,
    selector: ViewId,
    display: ViewId,
}

impl MonoColorDialog {
    pub fn new(initial: u8) -> Self {
        let mut dlg = Dialog::centered(36, 14, tr(MonoColorText::TITLE));
        let selector = dlg.add(MonoColorSelector::new(Rect::new(2, 3, 14, 7)).with_attr(initial));
        dlg.add(Label::new(Rect::new(2, 2, 10, 3), tr(MonoColorText::LABEL), Some(selector)));
        let display = dlg.add(ColorDisplay::new(Rect::new(16, 4, 34, 6), tr(MonoColorText::SAMPLE)));
        dlg.add(Button::new(Rect::new(8, 11, 18, 13), tr(MonoColorText::OK), cm::OK, bf::DEFAULT));
        dlg.add(Button::new(Rect::new(20, 11, 30, 13), tr(MonoColorText::CANCEL), cm::CANCEL, bf::NORMAL));
        dlg.select(selector);
        let mut d = MonoColorDialog { dlg, selector, display };
        d.sync();
        d
    }

    pub fn attr(&self) -> u8 {
        self.dlg.win.group.find::<MonoColorSelector>(self.selector).map(|s| s.attr()).unwrap_or(0)
    }

    fn sync(&mut self) {
        let a = self.attr() as Attr;
        if let Some(d) = self.dlg.win.group.find_mut::<ColorDisplay>(self.display) {
            d.color = a;
        }
    }
}

impl View for MonoColorDialog {
    crate::impl_group_core!(dlg.win.group);

    crate::view::impl_window_wrapper!(dialog dlg);

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.dlg.handle_event(ev, ctx);
        self.sync();
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        self.dlg.valid(command, ctx)
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::U32(self.attr() as u32)
    }

    fn set_data(&mut self, value: &Value) {
        if let Some(s) = self.dlg.win.group.find_mut::<MonoColorSelector>(self.selector) {
            s.set_data(value);
        }
        self.sync();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::sf;

    #[test]
    fn grid_navigation() {
        let mut s = MonoColorSelector::new(Rect::new(0, 0, 12, 4)).with_attr(0x70);
        assert_eq!(s.index, mono_index_for(0x70));
        s.vs.state |= sf::FOCUSED;
        let mut ctx = Ctx::new();
        let mut press = |s: &mut MonoColorSelector, k| {
            let mut e = Event::KeyDown(crate::event::KeyEvent::new(k, Mods::NONE));
            s.handle_event(&mut e, &mut ctx);
        };
        press(&mut s, Key::Right);
        assert_eq!(s.attr(), mono_attr_at(s.index));
        press(&mut s, Key::Down);
        assert_ne!(s.index, mono_index_for(0x70));
    }

    #[test]
    fn dialog_returns_attr() {
        let d = MonoColorDialog::new(0x07);
        assert_eq!(d.attr(), 0x07);
    }

    #[test]
    fn draws_in_window() {
        use crate::platform::HeadlessBackend;
        use crate::program::Program;
        let mut app = Program::new(Box::new(HeadlessBackend::new(50, 20)), None, None);
        let d = MonoColorDialog::new(0x77);
        app.insert_window(d);
        app.redraw();
        let t = app.screen_text();
        assert!(t.contains("Monochrome") || t.contains("Монохром"), "{t}");
    }
}
