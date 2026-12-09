//! Сетка свойств «имя — значение» ([`PropertyGrid`]).
//!
//! Две колонки, прокрутка стрелками, F2 — правка строки, пробел на
//! логическом свойстве переключает «да/нет». Текст правится в ячейке
//! «Значение»; перечисление (`PropKind::Enum`) — выпадающий список ([`ComboWindow`]).

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, KeyEvent, Mods};
use crate::geometry::{Point, Rect};
use crate::locale::tr;
use crate::text::fit_width;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, View, ViewState};
use crate::widgets::combo::ComboWindow;
use crate::widgets::listnav::{HomeEnd, ListKeys};
use crate::widgets::Align;

const GRID_KEYS: ListKeys = ListKeys { home_end: HomeEnd::Page, ctrl_home_end: true, ctrl_page: true };
const TAG_ENUM: u16 = 0xFF51;
const TEXT_LIMIT: usize = 65536;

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
    /// Строка `Text`, правка прямо в колонке «Значение».
    text_edit_row: Option<usize>,
    text_edit_buf: String,
    text_edit_cursor: usize,
}

impl PropertyGrid {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        PropertyGrid {
            vs,
            props: Vec::new(),
            row: 0,
            top: 0,
            name_width: 16,
            editing_row: None,
            text_edit_row: None,
            text_edit_buf: String::new(),
            text_edit_cursor: 0,
        }
    }

    pub fn set_properties(&mut self, props: Vec<Property>) {
        let selected = self.props.get(self.row).map(|p| p.name.clone());
        self.cancel_text_edit();
        self.props = props;
        let row = selected.and_then(|name| self.props.iter().position(|p| p.name == name)).unwrap_or(0);
        self.row = row;
        self.top = self.top.min(row);
        self.move_row(row);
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
        (self.vs.size.y - 1).max(1) as usize
    }

    fn name_columns(&self) -> i32 {
        self.name_width.clamp(1, (self.vs.size.x / 2).min(self.vs.size.x - 5).max(1))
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
            PropKind::Enum(opts) => {
                let label = p.value.parse::<usize>().ok().and_then(|i| opts.get(i)).cloned().unwrap_or_else(|| p.value.clone());
                format!("{label} ▼")
            }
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
            PropKind::Text => self.begin_text_edit(),
            PropKind::Enum(_) => self.open_enum_popup(ctx),
        }
    }

    fn begin_text_edit(&mut self) {
        let Some(p) = self.props.get(self.row) else { return };
        if !matches!(p.kind, PropKind::Text) {
            return;
        }
        self.text_edit_row = Some(self.row);
        self.text_edit_buf = p.value.clone();
        self.text_edit_cursor = self.text_edit_buf.chars().count();
        self.vs.show_cursor();
    }

    fn cancel_text_edit(&mut self) {
        self.text_edit_row = None;
        self.text_edit_buf.clear();
        self.text_edit_cursor = 0;
        self.vs.hide_cursor();
    }

    fn commit_text_edit(&mut self, ctx: &mut Ctx) {
        let Some(row) = self.text_edit_row.take() else { return };
        self.vs.hide_cursor();
        let text = std::mem::take(&mut self.text_edit_buf);
        self.text_edit_cursor = 0;
        self.apply_input(row, &text, ctx);
    }

    fn text_edit_key(&mut self, k: KeyEvent) {
        let char_count = || self.text_edit_buf.chars().count();
        match k.key {
            Key::Char(c) if k.mods == Mods::NONE && !c.is_control() => {
                if self.text_edit_buf.chars().count() >= TEXT_LIMIT {
                    return;
                }
                let byte = self.text_edit_buf.char_indices().nth(self.text_edit_cursor).map(|(i, _)| i).unwrap_or(self.text_edit_buf.len());
                self.text_edit_buf.insert(byte, c);
                self.text_edit_cursor = crate::text::ceil_boundary(&self.text_edit_buf.chars().collect::<Vec<_>>(), self.text_edit_cursor + 1);
            }
            Key::Backspace if k.mods == Mods::NONE => {
                if self.text_edit_cursor == 0 {
                    return;
                }
                let chars: Vec<_> = self.text_edit_buf.chars().collect();
                let prev = crate::text::prev_boundary(&chars, self.text_edit_cursor);
                self.remove_text(prev, self.text_edit_cursor);
                self.text_edit_cursor = prev;
            }
            Key::Del if k.mods == Mods::NONE => {
                if self.text_edit_cursor >= char_count() {
                    return;
                }
                let chars: Vec<_> = self.text_edit_buf.chars().collect();
                self.remove_text(self.text_edit_cursor, crate::text::next_boundary(&chars, self.text_edit_cursor));
            }
            Key::Left if k.mods == Mods::NONE => {
                self.text_edit_cursor = crate::text::prev_boundary(&self.text_edit_buf.chars().collect::<Vec<_>>(), self.text_edit_cursor);
            }
            Key::Right if k.mods == Mods::NONE => {
                let n = self.text_edit_buf.chars().count();
                if self.text_edit_cursor < n {
                    self.text_edit_cursor = crate::text::next_boundary(&self.text_edit_buf.chars().collect::<Vec<_>>(), self.text_edit_cursor);
                }
            }
            Key::Home if k.mods == Mods::NONE => self.text_edit_cursor = 0,
            Key::End if k.mods == Mods::NONE => self.text_edit_cursor = self.text_edit_buf.chars().count(),
            _ => {}
        }
    }

    fn remove_text(&mut self, from: usize, to: usize) {
        let byte = |col| self.text_edit_buf.char_indices().nth(col).map_or(self.text_edit_buf.len(), |(i, _)| i);
        self.text_edit_buf.replace_range(byte(from)..byte(to), "");
    }

    fn paste_text(&mut self, text: &str) {
        let remaining = TEXT_LIMIT.saturating_sub(self.text_edit_buf.chars().count());
        let cleaned: String = text.chars().filter(|c| !c.is_control()).collect();
        let mut count = 0;
        let text: String = crate::text::graphemes(&cleaned)
            .take_while(|g| {
                count += g.chars().count();
                count <= remaining
            })
            .collect();
        let byte = self.text_edit_buf.char_indices().nth(self.text_edit_cursor).map_or(self.text_edit_buf.len(), |(i, _)| i);
        self.text_edit_buf.insert_str(byte, &text);
        self.text_edit_cursor =
            crate::text::ceil_boundary(&self.text_edit_buf.chars().collect::<Vec<_>>(), self.text_edit_cursor + text.chars().count());
    }

    fn open_enum_popup(&mut self, ctx: &mut Ctx) {
        let row = self.row;
        let (opts, idx) = match self.props.get(row) {
            Some(p) if matches!(p.kind, PropKind::Enum(_)) => {
                let PropKind::Enum(opts) = &p.kind else { unreachable!() };
                let idx = p.value.parse::<usize>().unwrap_or(0).min(opts.len().saturating_sub(1));
                (opts.clone(), idx)
            }
            _ => return,
        };
        if opts.is_empty() {
            return;
        }
        self.editing_row = Some(row);
        let top = self.top;
        let sep_x = self.name_columns() + 1;
        let me = self.vs.id;
        let line_y = (row - top + 1) as i32;
        ctx.with_program(move |p| {
            let ht = (opts.len() as i32 + 2).clamp(3, 12);
            let width = (opts.iter().map(|s| crate::text::cstr_width(s)).max().unwrap_or(8) as i32 + 4).clamp(12, 48);
            let w = ComboWindow::new(Rect::new(0, 0, width, ht), opts, idx);
            let place = move |r: Rect, owner: Point| {
                let mut out = Rect::new(r.a.x + sep_x, r.a.y + line_y + 1, r.a.x + sep_x + width, r.a.y + line_y + 1 + ht);
                if out.b.y >= owner.y {
                    out.b.y = (r.a.y + line_y).max(1);
                    out.a.y = out.b.y - ht;
                    if out.a.y < 1 {
                        out.a.y = 1;
                        out.b.y = out.a.y + ht;
                    }
                }
                out
            };
            p.ctx.exec_placed(Box::new(w), Some(me), TAG_ENUM, me, Box::new(place));
        });
    }

    fn cycle_enum(&mut self, back: bool, ctx: &mut Ctx) {
        let Some(p) = self.props.get_mut(self.row) else { return };
        let PropKind::Enum(opts) = &p.kind else { return };
        if opts.is_empty() {
            return;
        }
        let cur = p.value.parse::<usize>().unwrap_or(0);
        let n = opts.len();
        let next = if back {
            if cur == 0 {
                n - 1
            } else {
                cur - 1
            }
        } else {
            (cur + 1) % n
        };
        p.value = next.to_string();
        let name = p.name.clone();
        ctx.message(cm::PROPGRID_VALUE_CHANGED, Info::Text { id: self.vs.id, text: name });
    }

    fn apply_enum_choice(&mut self, row: usize, text: &str, ctx: &mut Ctx) {
        let Some(p) = self.props.get_mut(row) else { return };
        let PropKind::Enum(opts) = &p.kind else { return };
        let Some(i) = opts.iter().position(|s| s == text) else { return };
        p.value = i.to_string();
        let name = p.name.clone();
        ctx.message(cm::PROPGRID_VALUE_CHANGED, Info::Text { id: self.vs.id, text: name });
    }

    fn apply_input(&mut self, row: usize, text: &str, ctx: &mut Ctx) {
        let Some(p) = self.props.get_mut(row) else { return };
        let name = p.name.clone();
        if !matches!(p.kind, PropKind::Text) {
            return;
        }
        p.value = text.to_string();
        ctx.message(cm::PROPGRID_VALUE_CHANGED, Info::Text { id: self.vs.id, text: name });
    }
}

impl View for PropertyGrid {
    crate::impl_view_basics!();

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }

    fn draw(&self, dc: &mut DrawCtx) {
        let h = self.vs.size.y.max(0);
        let w = self.vs.size.x.max(0);
        if w < 8 {
            return;
        }
        let nw = self.name_columns();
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
                b.move_str(1, tr("Property"), name_c);
                b.move_str(sep_x as usize + 1, tr("Value"), name_c);
            } else {
                b.move_str(sep_x as usize, "│", sep);
            }
            if line > 0 {
                let i = self.top + line as usize - 1;
                if i < self.props.len() {
                    let p = &self.props[i];
                    let row_attr = if i == self.row { sel } else { normal };
                    let name_fit = fit_width(&p.name, (nw - 1) as usize, Align::Left);
                    let editing = self.text_edit_row == Some(i);
                    let val = if editing { self.text_edit_buf.clone() } else { Self::display_value(p) };
                    let width = (w - sep_x - 2).max(1) as usize;
                    let mut first = 0;
                    if editing {
                        let prefix: String = val.chars().take(self.text_edit_cursor).collect();
                        let mut visible = crate::text::str_width(&prefix);
                        for g in crate::text::graphemes(&prefix) {
                            if visible < width {
                                break;
                            }
                            first += g.len();
                            visible -= crate::text::grapheme_width(g);
                        }
                    }
                    let val_fit = fit_width(&val[first..], width, Align::Left);
                    b.move_str(1, &name_fit, if i == self.row { sel } else { name_c });
                    let val_attr = if i == self.row { sel } else { val_c };
                    b.move_str((sep_x + 2) as usize, &val_fit, val_attr);
                    if editing {
                        let col = (sep_x + 2) as usize
                            + crate::text::str_width(&val[first..val.char_indices().nth(self.text_edit_cursor).map_or(val.len(), |(i, _)| i)]);
                        let cap = (w - 1) as usize;
                        if col < cap {
                            b.put_char(col, '_');
                            b.put_attribute(col, val_attr);
                        }
                    }
                    let _ = row_attr;
                }
            }
            dc.write_line(0, line, w, 1, &b);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_focused() {
            let paste = match &*ev {
                Event::Paste(text) => Some(text.clone()),
                Event::KeyDown(k) if k.key == Key::Char('v') && k.mods == Mods::CTRL => Some(ctx.clipboard.get()),
                _ => None,
            };
            if let Some(text) = paste {
                if self.text_edit_row.is_none() {
                    self.begin_text_edit();
                }
                if self.text_edit_row.is_some() {
                    self.paste_text(&text);
                    ev.clear();
                    return;
                }
            }
        }
        if let Event::KeyDown(k) = ev {
            if self.vs.is_focused() && self.text_edit_row.is_some() {
                if (k.key == Key::Enter && k.mods == Mods::NONE) || (k.key == Key::Tab && k.mods == Mods::NONE) {
                    self.commit_text_edit(ctx);
                    ev.clear();
                    return;
                }
                if k.key == Key::Esc && k.mods == Mods::NONE {
                    self.cancel_text_edit();
                    ev.clear();
                    return;
                }
                self.text_edit_key(*k);
                ev.clear();
                return;
            }
            if self.vs.is_focused() {
                if let Key::Char(c) = k.key {
                    if k.mods == Mods::NONE && !c.is_control() && matches!(self.props.get(self.row).map(|p| &p.kind), Some(PropKind::Text)) {
                        self.begin_text_edit();
                        self.text_edit_key(*k);
                        ev.clear();
                        return;
                    }
                }
                if (k.key == Key::F(2) || k.key == Key::Enter) && k.mods == Mods::NONE {
                    self.open_editor(ctx);
                    ev.clear();
                    return;
                }
                if k.mods == Mods::ALT {
                    if k.key == Key::Up && matches!(self.props.get(self.row).map(|p| &p.kind), Some(PropKind::Enum(_))) {
                        self.cycle_enum(true, ctx);
                        ev.clear();
                        return;
                    }
                    if k.key == Key::Down && matches!(self.props.get(self.row).map(|p| &p.kind), Some(PropKind::Enum(_))) {
                        self.cycle_enum(false, ctx);
                        ev.clear();
                        return;
                    }
                }
                if k.key == Key::Char(' ') && k.mods == Mods::NONE && matches!(self.props.get(self.row).map(|p| &p.kind), Some(PropKind::Bool)) {
                    self.toggle_bool(ctx);
                    ev.clear();
                    return;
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
            if self.text_edit_row.is_some() {
                self.commit_text_edit(ctx);
            }
            if self.vs.extent().contains(self.vs.make_local(m.pos)) {
                let local = self.vs.make_local(m.pos);
                let line = (local.y - 1).max(0) as usize;
                let i = self.top + line;
                if i < self.props.len() {
                    self.move_row(i);
                    if local.x > self.name_columns()
                        && (m.double
                            || matches!(self.props.get(i).map(|p| &p.kind), Some(PropKind::Enum(_)))
                            || matches!(self.props.get(i).map(|p| &p.kind), Some(PropKind::Text)))
                    {
                        self.open_editor(ctx);
                    }
                }
                ev.clear();
            }
        }
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        if command != cm::CANCEL {
            self.commit_text_edit(ctx);
        }
        true
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if tag == TAG_ENUM {
            let row = self.editing_row.take().unwrap_or(self.row);
            if command == cm::OK {
                if let Ok(w) = view.into_any().downcast::<ComboWindow>() {
                    if let Some(text) = w.selection() {
                        self.apply_enum_choice(row, &text, ctx);
                    }
                }
            }
            return;
        }
        self.editing_row = None;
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
    fn edits_graphemes_and_keeps_context_on_refresh() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 4));
        let rows = vec![Property::text("a", "a"), Property::text("b", "е\u{301}👩🏽‍💻")];
        g.set_properties(rows.clone());
        g.move_row(1);
        g.set_properties(rows);
        assert_eq!(g.current_row(), 1);
        g.begin_text_edit();
        g.text_edit_key(KeyEvent::new(Key::Backspace, Mods::NONE));
        assert_eq!(g.text_edit_buf, "е\u{301}");
        g.text_edit_key(KeyEvent::new(Key::Backspace, Mods::NONE));
        assert_eq!(g.text_edit_buf, "");
    }

    #[test]
    fn validation_commits_pending_text_and_paste() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 4));
        g.vs.state |= crate::view::sf::FOCUSED;
        g.set_properties(vec![Property::text("a", "")]);
        g.begin_text_edit();
        let mut ctx = Ctx::new();
        g.handle_event(&mut Event::Paste("е\u{301}👩🏽‍💻".into()), &mut ctx);
        assert!(g.valid(cm::VALID, &mut ctx));
        assert_eq!(g.value("a"), Some("е\u{301}👩🏽‍💻"));
    }

    #[test]
    fn paste_limit_does_not_split_grapheme_and_empty_refresh_resets_row() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 4));
        g.set_properties(vec![Property::text("a", ""), Property::text("b", "")]);
        g.move_row(1);
        g.set_properties(vec![]);
        assert_eq!(g.current_row(), 0);
        g.text_edit_buf = "x".repeat(TEXT_LIMIT - 1);
        g.text_edit_cursor = TEXT_LIMIT - 1;
        g.paste_text("е\u{301}");
        assert_eq!(g.text_edit_buf.chars().count(), TEXT_LIMIT - 1);
    }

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

    #[test]
    fn enum_value_shows_dropdown_marker() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 6));
        g.set_properties(vec![Property::enum_choice("align", &["Left", "Center", "Right"], 1)]);
        let mut app = Program::new(Box::new(HeadlessBackend::new(50, 12)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(2, 2, 44, 10), "Props", 0);
        w.add(g);
        app.insert_window(w);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains('▼'), "ожидали маркер списка:\n{s}");
        assert!(s.contains("Center"), "ожидали текущий вариант:\n{s}");
    }

    #[test]
    fn text_edits_inline() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 6));
        g.set_properties(vec![Property::text("title", "Old")]);
        g.row = 0;
        let mut ctx = Ctx::new();
        g.begin_text_edit();
        g.text_edit_key(KeyEvent::new(Key::Char('X'), Mods::NONE));
        g.commit_text_edit(&mut ctx);
        assert_eq!(g.value("title"), Some("OldX"));
    }

    #[test]
    fn enum_cycles_with_alt_arrows() {
        let mut g = PropertyGrid::new(Rect::new(0, 0, 40, 8));
        g.set_properties(vec![Property::enum_choice("t", &["A", "B", "C"], 0)]);
        let mut ctx = Ctx::new();
        g.cycle_enum(false, &mut ctx);
        assert_eq!(g.value("t"), Some("1"));
        g.cycle_enum(true, &mut ctx);
        assert_eq!(g.value("t"), Some("0"));
    }
}
