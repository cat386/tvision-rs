//! Сетка свойств «имя — значение» ([`PropertyGrid`]).
//!
//! Две колонки, прокрутка стрелками, F2 — правка строки, пробел на
//! логическом свойстве переключает «да/нет». Текст и перечисление вводятся
//! через модальное окно ввода.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::Rect;
use crate::locale::tr;
use crate::text::fit_width;
use crate::widgets::Align;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};
use crate::widgets::button::{bf, Button};
use crate::widgets::dialog::Dialog;
use crate::widgets::inputline::InputLine;
use crate::widgets::listnav::{HomeEnd, ListKeys};
use crate::widgets::msgbox::MsgBoxText;
use crate::widgets::statictext::Label;

const GRID_KEYS: ListKeys = ListKeys { home_end: HomeEnd::Page, ctrl_home_end: true, ctrl_page: true };
const TAG_EDIT: u16 = 0xFF50;

/// Тип значения в строке.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropKind {
    Text,
    Bool,
    ReadOnly,
    Enum(Vec<String>),
}

/// Одна строка свойств.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub kind: PropKind,
    pub value: String,
}

impl Property {
    pub fn text(name: &str, value: &str) -> Self {
        Property { name: name.into(), kind: PropKind::Text, value: value.into() }
    }

    pub fn boolean(name: &str, on: bool) -> Self {
        Property { name: name.into(), kind: PropKind::Bool, value: if on { "1" } else { "0" }.into() }
    }

    pub fn read_only(name: &str, value: &str) -> Self {
        Property { name: name.into(), kind: PropKind::ReadOnly, value: value.into() }
    }

    pub fn enum_choice(name: &str, options: &[&str], selected: usize) -> Self {
        Property { name: name.into(), kind: PropKind::Enum(options.iter().map(|s| s.to_string()).collect()), value: selected.to_string() }
    }
}

pub const PROPGRID_PALETTE: &[u8] = b"\x06\x07\x08\x09\x1a\x01";

/// Сетка «свойство / значение».
pub struct PropertyGrid {
    pub vs: ViewState,
    props: Vec<Property>,
    row: usize,
    top: usize,
    pub name_width: i32,
    editing_row: Option<usize>,
}

impl PropertyGrid {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        PropertyGrid { vs, props: Vec::new(), row: 0, top: 0, name_width: 16, editing_row: None }
    }

    pub fn set_properties(&mut self, props: Vec<Property>) {
        self.props = props;
        self.row = 0;
        self.top = 0;
    }

    pub fn properties(&self) -> &[Property] {
        &self.props
    }

    pub fn current_row(&self) -> usize {
        self.row
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.props.iter().find(|p| p.name == name).map(|p| p.value.as_str())
    }

    pub fn set_value(&mut self, name: &str, value: &str) -> bool {
        let Some(p) = self.props.iter_mut().find(|p| p.name == name) else { return false };
        if matches!(p.kind, PropKind::ReadOnly) {
            return false;
        }
        p.value = value.to_string();
        true
    }

    fn page(&self) -> usize {
        self.vs.size.y.max(1) as usize
    }

    fn display_value(p: &Property) -> String {
        match &p.kind {
            PropKind::Bool => {
                if p.value == "1" || p.value.eq_ignore_ascii_case("true") {
                    tr("Yes").into()
                } else {
                    tr("No").into()
                }
            }
            PropKind::Enum(opts) => p
                .value
                .parse::<usize>()
                .ok()
                .and_then(|i| opts.get(i))
                .cloned()
                .unwrap_or_else(|| p.value.clone()),
            _ => p.value.clone(),
        }
    }

    fn move_row(&mut self, next: usize) {
        if self.props.is_empty() {
            return;
        }
        self.row = next.min(self.props.len() - 1);
        let page = self.page();
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + page {
            self.top = self.row + 1 - page;
        }
    }

    fn toggle_bool(&mut self, ctx: &mut Ctx) {
        let Some(p) = self.props.get_mut(self.row) else { return };
        if !matches!(p.kind, PropKind::Bool) {
            return;
        }
        let on = p.value == "1" || p.value.eq_ignore_ascii_case("true");
        p.value = if on { "0" } else { "1" }.into();
        let name = p.name.clone();
        ctx.message(cm::PROPGRID_VALUE_CHANGED, Info::Text { id: self.vs.id, text: name });
    }

    fn open_editor(&mut self, ctx: &mut Ctx) {
        let row = self.row;
        let Some(p) = self.props.get(row) else { return };
        ctx.message(cm::PROPGRID_ACTIVATED, Info::Text { id: self.vs.id, text: p.name.clone() });
        match &p.kind {
            PropKind::Bool => self.toggle_bool(ctx),
            PropKind::ReadOnly => {}
            PropKind::Text => {
                self.editing_row = Some(row);
                let d = build_input_dialog(&p.name, &format!("{}:", p.name), &p.value, 120);
                ctx.exec(Box::new(d), Some(self.vs.id), TAG_EDIT);
            }
            PropKind::Enum(opts) => {
                self.editing_row = Some(row);
                let hint = opts.iter().enumerate().map(|(i, s)| format!("{i}={s}")).collect::<Vec<_>>().join(", ");
                let initial = format!("{} ({})", p.value, hint);
                let d = build_input_dialog(&p.name, &format!("{}:", p.name), &initial, 200);
                ctx.exec(Box::new(d), Some(self.vs.id), TAG_EDIT);
            }
        }
    }

    fn apply_input(&mut self, row: usize, text: &str, ctx: &mut Ctx) {
        let Some(p) = self.props.get_mut(row) else { return };
        let name = p.name.clone();
        match &p.kind {
            PropKind::Text => {
                p.value = text.trim().to_string();
            }
            PropKind::Enum(opts) => {
                let n: usize = text.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                p.value = n.min(opts.len().saturating_sub(1)).to_string();
            }
            _ => return,
        }
        ctx.message(cm::PROPGRID_VALUE_CHANGED, Info::Text { id: self.vs.id, text: name });
    }
}

fn build_input_dialog(title: &str, label: &str, initial: &str, limit: usize) -> Dialog {
    let label_w = crate::text::cstr_width(label) as i32;
    let w = (label_w + 32).clamp(34, 72);
    let mut d = Dialog::centered(w, 8, title);
    let il = d.add(InputLine::new(Rect::new(4 + label_w, 2, w - 3, 3), limit));
    d.add(Label::new(Rect::new(2, 2, 3 + label_w, 3), label, Some(il)));
    d.add(Button::new(Rect::new(w - 24, 5, w - 14, 7), tr(MsgBoxText::OK), cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(w - 12, 5, w - 2, 7), tr(MsgBoxText::CANCEL), cm::CANCEL, bf::NORMAL));
    d.select(il);
    if let Some(v) = d.win.group.find_mut::<InputLine>(il) {
        v.set_text(initial);
    }
    d
}

impl View for PropertyGrid {
    crate::impl_view_basics!();

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }

    fn draw(&self, dc: &mut DrawCtx) {
        let h = self.vs.size.y.max(0) as i32;
        let w = self.vs.size.x.max(0) as i32;
        let nw = self.name_width.clamp(4, w - 5);
        let sep_x = nw + 1;
        let normal = dc.color(1);
        let name_c = dc.color(2);
        let val_c = dc.color(3);
        let sel = dc.color(4);
        let sep = dc.color(5);
        for line in 0..h {
            let mut b = DrawBuffer::new(w as usize);
            b.move_char(0, ' ', normal, w as usize);
            if line == 0 {
                b.move_str(1, &tr("Property"), name_c);
                b.move_str(sep_x as usize + 1, &tr("Value"), name_c);
            } else {
                b.move_str(sep_x as usize, "│", sep);
            }
            if line > 0 {
                let i = self.top + line as usize - 1;
                if i < self.props.len() {
                let p = &self.props[i];
                let row_attr = if i == self.row { sel } else { normal };
                let name_fit = fit_width(&p.name, (nw - 1) as usize, Align::Left);
                let val = Self::display_value(p);
                let val_fit = fit_width(&val, (w - sep_x - 2).max(1) as usize, Align::Left);
                b.move_str(1, &name_fit, if i == self.row { sel } else { name_c });
                b.move_str((sep_x + 2) as usize, &val_fit, if i == self.row { sel } else { val_c });
                let _ = row_attr;
                }
            }
            dc.write_line(0, line, w, 1, &b);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if let Event::KeyDown(k) = ev {
            if self.vs.is_focused() {
                if k.key == Key::F(2) && k.mods == Mods::NONE {
                    self.open_editor(ctx);
                    ev.clear();
                    return;
                }
                if k.key == Key::Char(' ') && k.mods == Mods::NONE {
                    if matches!(self.props.get(self.row).map(|p| &p.kind), Some(PropKind::Bool)) {
                        self.toggle_bool(ctx);
                        ev.clear();
                        return;
                    }
                }
                if let Some(mv) = GRID_KEYS.action(k.key, k.mods) {
                    let len = self.props.len();
                    let next = mv.target(self.row, len, self.top, self.page(), self.page().saturating_sub(1).max(1));
                    self.move_row(next);
                    ev.clear();
                    return;
                }
            }
        }
        if let Event::MouseDown(m) = ev {
            if self.vs.extent().contains(self.vs.make_local(m.pos)) {
                let local = self.vs.make_local(m.pos);
                let line = (local.y - 1).max(0) as usize;
                let i = self.top + line;
                if i < self.props.len() {
                    self.move_row(i);
                    if local.x > self.name_width && m.double {
                        self.open_editor(ctx);
                    }
                }
                ev.clear();
            }
        }
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if tag != TAG_EDIT || command != cm::OK {
            self.editing_row = None;
            return;
        }
        let row = self.editing_row.take().unwrap_or(self.row);
        let text = view.into_any().downcast::<Dialog>().ok().and_then(|d| match d.win.group.get_data() {
            Value::List(list) => list.into_iter().find_map(|x| if let Value::Str(s) = x { Some(s) } else { None }),
            _ => None,
        });
        if let Some(s) = text {
            self.apply_input(row, &s, ctx);
        }
    }

    fn palette(&self) -> &'static [u8] {
        PROPGRID_PALETTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::HeadlessBackend;
    use crate::program::Program;

    #[test]
    fn bool_toggle() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 8));
        g.set_properties(vec![Property::boolean("visible", true)]);
        let mut ctx = Ctx::new();
        g.toggle_bool(&mut ctx);
        assert_eq!(g.value("visible"), Some("0"));
    }

    #[test]
    fn draws_header() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 6));
        g.set_properties(vec![Property::text("width", "100")]);
        let mut app = Program::new(Box::new(HeadlessBackend::new(50, 12)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(2, 2, 44, 10), "Props", 0);
        w.add(g);
        app.insert_window(w);
        app.redraw();
        assert!(app.screen_text().contains("Property"));
    }
}