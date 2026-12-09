//! Мастер по шагам (`Wizard` / [`WizardDialog`]).
//!
//! Последовательные страницы в одном диалоге: «Назад», «Далее» / «Готово»,
//! «Отмена». В отличие от [`crate::TabView`], произвольно переключать шаги
//! нельзя — только назад и вперёд с проверкой [`Group::valid`] на странице.
//!
//! ```ignore
//! let mut w = WizardDialog::new("Установка", 52, 16);
//! let p0 = w.add_step("~П~риветствие");
//! w.page_mut(p0).add(StaticText::new(Rect::new(1, 1, 40, 3), "Добро пожаловать"));
//! let (cmd, w) = app.exec_dialog(w);
//! ```

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Mods};
use crate::geometry::Rect;
use crate::group::Group;
use crate::locale::tr;
use crate::text::{strip_tildes, str_width};
use crate::view::{default_handle_event, gf, of, sf, Ctx, DrawCtx, View, ViewId};
use crate::widgets::button::{bf, Button};
use crate::widgets::dialog::Dialog;
use crate::widgets::statictext::StaticText;

/// Палитра мастера (как у вкладок — цвета диалога).
pub const WIZARD_PALETTE: &[u8] = b"\x10\x1B\x06\x12\x01";

/// Внутренние команды кнопок навигации.
const CM_WIZARD_BACK: u16 = 0xFF30;
const CM_WIZARD_NEXT: u16 = 0xFF31;

const HEADER: i32 = 1;

/// Тексты (ключи [`tr`]).
pub struct WizardText;
impl WizardText {
    pub const STEP: &'static str = "Step";
    pub const OF: &'static str = "of";
    pub const BACK: &'static str = "< ~B~ack";
    pub const NEXT: &'static str = "~N~ext >";
    pub const FINISH: &'static str = "~F~inish";
    pub const CANCEL: &'static str = "Cancel";
}

struct Step {
    title: String,
    page: ViewId,
}

/// Тело мастера: шапка с номером шага и одна видимая страница.
pub struct Wizard {
    pub group: Group,
    steps: Vec<Step>,
    current: usize,
}

impl Wizard {
    pub fn new(bounds: Rect) -> Self {
        let mut group = Group::new(bounds);
        group.vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Wizard { group, steps: Vec::new(), current: 0 }
    }

    pub fn id(&self) -> ViewId {
        self.group.vs.id
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn current(&self) -> usize {
        self.current
    }

    fn page_rect(&self) -> Rect {
        let s = self.group.vs.size;
        Rect::new(0, HEADER.min(s.y), s.x, s.y)
    }

    /// Добавить шаг с заголовком (тильды — горячие буквы не используются).
    pub fn add_step(&mut self, title: &str) -> usize {
        let mut page = Group::new(self.page_rect());
        page.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        page.vs.options |= of::SELECTABLE;
        if !self.steps.is_empty() {
            page.vs.state &= !sf::VISIBLE;
        }
        let id = self.group.insert(Box::new(page));
        self.steps.push(Step { title: title.to_string(), page: id });
        self.steps.len() - 1
    }

    pub fn page_mut(&mut self, i: usize) -> &mut Group {
        let id = self.steps[i].page;
        self.group.find_mut::<Group>(id).expect("страница мастера")
    }

    pub fn page(&self, i: usize) -> Option<&Group> {
        self.steps.get(i).and_then(|s| self.group.find::<Group>(s.page))
    }

    fn show_page(&mut self, i: usize) {
        if i >= self.steps.len() {
            return;
        }
        let old = self.steps[self.current].page;
        let new = self.steps[i].page;
        if let Some(v) = self.group.view_mut(old) {
            v.set_state(sf::VISIBLE, false);
        }
        if let Some(v) = self.group.view_mut(new) {
            v.set_state(sf::VISIBLE, true);
        }
        self.current = i;
    }

    fn header_text(&self) -> String {
        if self.steps.is_empty() {
            return String::new();
        }
        format!(
            "{} {} {} {} — {}",
            tr(WizardText::STEP),
            self.current + 1,
            tr(WizardText::OF),
            self.steps.len(),
            strip_tildes(&self.steps[self.current].title)
        )
    }

    /// Предыдущий шаг. `false` на первом шаге.
    pub fn back(&mut self, ctx: &mut Ctx) -> bool {
        if self.current == 0 {
            return false;
        }
        self.show_page(self.current - 1);
        let idx = self.group.index_of(self.steps[self.current].page);
        self.group.set_current(idx, ctx);
        ctx.message(cm::WIZARD_PAGE_CHANGED, Info::Progress { id: self.id(), value: self.current as i64 });
        true
    }

    /// Следующий шаг после `valid` текущей страницы. `false`, если проверка не прошла или это последний шаг.
    pub fn next(&mut self, ctx: &mut Ctx) -> bool {
        if self.current + 1 >= self.steps.len() {
            return false;
        }
        if !self.group.valid(cm::RELEASED_FOCUS, ctx) {
            return false;
        }
        self.show_page(self.current + 1);
        let idx = self.group.index_of(self.steps[self.current].page);
        self.group.set_current(idx, ctx);
        ctx.message(cm::WIZARD_PAGE_CHANGED, Info::Progress { id: self.id(), value: self.current as i64 });
        true
    }

    /// На последнем шаге и страница проходит `valid`.
    pub fn can_finish(&mut self, ctx: &mut Ctx) -> bool {
        !self.steps.is_empty() && self.current + 1 == self.steps.len() && self.group.valid(cm::OK, ctx)
    }
}

impl View for Wizard {
    crate::impl_group_basics!(group);

    fn draw(&self, dc: &mut DrawCtx) {
        let size = self.group.vs.size;
        {
            let mut hdc = dc.sub(Rect::new(0, 0, size.x, size.y), WIZARD_PALETTE);
            let normal = hdc.color(1);
            let title = hdc.color(3);
            let w = size.x.max(0) as usize;
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', normal, w);
            let info = self.header_text();
            let tw = str_width(&info);
            if tw < w {
                b.move_str((w - tw) / 2, &info, title);
            } else {
                b.move_str(0, &info, title);
            }
            hdc.write_line(0, 0, size.x, 1, &b);
            hdc.fill(Rect::new(0, HEADER.min(size.y), size.x, size.y), ' ', hdc.color(4));
        }
        self.group.draw_children(dc);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.group.vs, ev, ctx);
        if let Event::KeyDown(k) = ev {
            if k.mods == Mods::ALT {
                if let Some(c) = k.alt_char() {
                    if c.eq_ignore_ascii_case(&'b') && self.back(ctx) {
                        ev.clear();
                        return;
                    }
                    if c.eq_ignore_ascii_case(&'n') && self.next(ctx) {
                        ev.clear();
                        return;
                    }
                }
            }
        }
        self.group.handle_group_event(ev, ctx);
    }
}

/// Диалог-мастер с кнопками навигации.
pub struct WizardDialog {
    pub dlg: Dialog,
    wizard_id: ViewId,
    back_id: ViewId,
    next_id: ViewId,
    progress_id: ViewId,
}

impl WizardDialog {
    pub fn new(title: &str, width: i32, height: i32) -> Self {
        let mut dlg = Dialog::centered(width, height, title);
        let progress_id = dlg.add(StaticText::new(Rect::new(2, 2, width - 2, 3), ""));
        let wizard_id =
            dlg.add(Wizard::new(Rect::new(2, 3, width - 2, height - 5)));
        let back_id = dlg.add(Button::new(Rect::new(2, height - 3, 14, height - 1), tr(WizardText::BACK), CM_WIZARD_BACK, bf::NORMAL));
        let next_id = dlg.add(Button::new(Rect::new(width - 16, height - 3, width - 2, height - 1), tr(WizardText::NEXT), CM_WIZARD_NEXT, bf::DEFAULT));
        dlg.add(Button::new(Rect::new(width / 2 - 6, height - 3, width / 2 + 6, height - 1), tr(WizardText::CANCEL), cm::CANCEL, bf::NORMAL));
        let mut w = WizardDialog { dlg, wizard_id, back_id, next_id, progress_id };
        w.sync_nav();
        w
    }

    pub fn wizard(&self) -> Option<&Wizard> {
        self.dlg.win.group.find::<Wizard>(self.wizard_id)
    }

    pub fn wizard_mut(&mut self) -> Option<&mut Wizard> {
        self.dlg.win.group.find_mut::<Wizard>(self.wizard_id)
    }

    /// Добавить шаг; см. [`Wizard::add_step`].
    pub fn add_step(&mut self, title: &str) -> usize {
        let i = self.wizard_mut().expect("wizard").add_step(title);
        self.sync_nav();
        i
    }

    pub fn page_mut(&mut self, i: usize) -> &mut Group {
        self.wizard_mut().expect("wizard").page_mut(i)
    }

    pub fn current_page(&self) -> usize {
        self.wizard().map(|w| w.current()).unwrap_or(0)
    }

    fn sync_nav(&mut self) {
        let (on_first, on_last, header) = {
            let Some(w) = self.wizard() else { return };
            (
                w.current() == 0,
                !w.is_empty() && w.current() + 1 == w.len(),
                w.header_text(),
            )
        };
        if let Some(b) = self.dlg.win.group.find_mut::<Button>(self.back_id) {
            b.set_state(sf::DISABLED, on_first);
        }
        if let Some(n) = self.dlg.win.group.find_mut::<Button>(self.next_id) {
            n.title = if on_last { tr(WizardText::FINISH).into() } else { tr(WizardText::NEXT).into() };
            n.flags = if on_last { bf::DEFAULT } else { bf::NORMAL };
            n.am_default = on_last;
        }
        if let Some(p) = self.dlg.win.group.find_mut::<StaticText>(self.progress_id) {
            p.text = header;
        }
    }

    fn on_back(&mut self, ctx: &mut Ctx) {
        if self.wizard_mut().is_some_and(|w| w.back(ctx)) {
            self.sync_nav();
        }
    }

    fn on_next(&mut self, ctx: &mut Ctx) {
        let Some(w) = self.wizard_mut() else { return };
        let last = w.current() + 1 >= w.len();
        if last {
            if w.can_finish(ctx) {
                ctx.message(cm::WIZARD_FINISHED, Info::Id(w.id()));
                ctx.end_modal(cm::OK);
            }
        } else if w.next(ctx) {
            self.sync_nav();
        }
    }
}

impl View for WizardDialog {
    crate::impl_group_core!(dlg.win.group);

    crate::view::impl_window_wrapper!(dialog dlg);

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if ev.command() == Some(CM_WIZARD_BACK) {
            self.on_back(ctx);
            ev.clear();
            return;
        }
        if ev.command() == Some(CM_WIZARD_NEXT) {
            self.on_next(ctx);
            ev.clear();
            return;
        }
        self.dlg.handle_event(ev, ctx);
        self.sync_nav();
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        self.dlg.valid(command, ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::HeadlessBackend;
    use crate::program::Program;

    #[test]
    fn three_steps_navigation() {
        let mut w = WizardDialog::new("Test", 40, 12);
        for t in ["One", "Two", "Three"] {
            let i = w.add_step(t);
            w.page_mut(i).add(StaticText::new(Rect::new(1, 1, 10, 2), t));
        }
        assert_eq!(w.current_page(), 0);
        let mut ctx = Ctx::new();
        let wiz = w.wizard_mut().unwrap();
        assert!(wiz.next(&mut ctx));
        assert_eq!(wiz.current(), 1);
        assert!(wiz.back(&mut ctx));
        assert_eq!(wiz.current(), 0);
    }

    #[test]
    fn draws() {
        let mut w = WizardDialog::new("Setup", 44, 14);
        let p = w.add_step("Start");
        w.page_mut(p).add(StaticText::new(Rect::new(1, 1, 20, 2), "Hello"));
        let mut app = Program::new(Box::new(HeadlessBackend::new(60, 20)), None, None);
        app.insert_window(w);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Setup") && s.contains("Step"), "{s}");
    }
}