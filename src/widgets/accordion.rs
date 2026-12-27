//! Аккордеон (`Accordion`) с раскрываемыми секциями.
//!
//! Заголовок секции раскрывается пробелом/Enter или щелчком мышью.
//! Изменение рассылается командой [`cm::ACCORDION_CHANGED`].

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{of, Ctx, DrawCtx, Value, View, ViewState};

pub const ACCORDION_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccordionSection {
    pub title: String,
    pub text: String,
    pub open: bool,
}

impl AccordionSection {
    pub fn new(title: &str, text: &str) -> Self {
        AccordionSection { title: title.into(), text: text.into(), open: false }
    }

    pub fn open(title: &str, text: &str) -> Self {
        AccordionSection { title: title.into(), text: text.into(), open: true }
    }
}

pub struct Accordion {
    pub vs: ViewState,
    sections: Vec<AccordionSection>,
    selected: usize,
}

impl Accordion {
    pub fn new(bounds: Rect, sections: &[AccordionSection]) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Accordion { vs, sections: sections.to_vec(), selected: 0 }
    }

    pub fn sections(&self) -> &[AccordionSection] {
        &self.sections
    }

    pub fn set_sections(&mut self, sections: &[AccordionSection]) {
        self.sections = sections.to_vec();
        self.selected = self.selected.min(self.sections.len().saturating_sub(1));
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn is_open(&self, index: usize) -> bool {
        self.sections.get(index).is_some_and(|section| section.open)
    }

    pub fn set_open(&mut self, index: usize, open: bool) {
        if let Some(section) = self.sections.get_mut(index) {
            section.open = open;
        }
    }

    pub fn toggle(&mut self, index: usize, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        if let Some(section) = self.sections.get_mut(index) {
            section.open = !section.open;
            ctx.message(cm::ACCORDION_CHANGED, Info::Progress { id: self.vs.id, value: index as i64 });
        }
    }

    fn index_at_row(&self, row: usize) -> Option<usize> {
        let mut y = 0usize;
        for (i, section) in self.sections.iter().enumerate() {
            if row == y {
                return Some(i);
            }
            y += 1;
            if section.open {
                y += section.text.lines().count().max(1);
            }
        }
        None
    }

    fn move_selected(&mut self, delta: i32) {
        if self.sections.is_empty() {
            return;
        }
        let next = (self.selected as i32 + delta).clamp(0, self.sections.len() as i32 - 1);
        self.selected = next as usize;
    }
}

impl View for Accordion {
    fn size_hint(&self) -> Option<Point> {
        let width = self.sections.iter().map(|section| str_width(&section.title) + 4).max().unwrap_or(20) as i32;
        let height = self.sections.iter().map(|section| 1 + if section.open { section.text.lines().count().max(1) } else { 0 }).sum::<usize>() as i32;
        Some(Point::new(width, height.max(1)))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let width = self.vs.size.x.max(0) as usize;
        let height = self.vs.size.y.max(0) as usize;
        let normal = dc.color(1);
        let selected = dc.color(2);
        let mut b = DrawBuffer::new(width);
        let mut y = 0usize;
        for (i, section) in self.sections.iter().enumerate() {
            if y >= height {
                break;
            }
            b.move_char(0, ' ', normal, width);
            let marker = if section.open { '▼' } else { '►' };
            let attr = if i == self.selected && self.vs.is_focused() { selected } else { normal };
            b.move_char(0, marker, attr, 1);
            b.move_str(2, &section.title, attr);
            dc.write_line(0, y as i32, self.vs.size.x, 1, &b);
            y += 1;
            if section.open {
                for line in section.text.lines().take(height.saturating_sub(y)) {
                    b.move_char(0, ' ', normal, width);
                    b.move_str(2, line, normal);
                    dc.write_line(0, y as i32, self.vs.size.x, 1, &b);
                    y += 1;
                }
                if section.text.is_empty() {
                    y += 1;
                }
            }
        }
    }

    fn palette(&self) -> &'static [u8] {
        ACCORDION_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        match ev {
            Event::KeyDown(k) if self.vs.is_focused() && k.mods == Mods::NONE => {
                match k.key {
                    Key::Up => self.move_selected(-1),
                    Key::Down => self.move_selected(1),
                    Key::Home => self.selected = 0,
                    Key::End => self.selected = self.sections.len().saturating_sub(1),
                    Key::Enter | Key::Char(' ') => {
                        self.toggle(self.selected, ctx);
                        ev.clear();
                        return;
                    }
                    _ => return,
                }
                ev.clear();
            }
            Event::MouseDown(m) => {
                let y = self.vs.make_local(m.pos).y.max(0) as usize;
                if let Some(index) = self.index_at_row(y) {
                    self.selected = index;
                    self.toggle(index, ctx);
                }
                ev.clear();
            }
            _ => {}
        }
    }

    fn get_data(&self) -> Value {
        let values = self.sections.iter().map(|section| Value::U32(u32::from(section.open))).collect();
        Value::List(values)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::List(values) = value {
            for (section, value) in self.sections.iter_mut().zip(values) {
                section.open = match value {
                    Value::U32(v) => *v != 0,
                    Value::Int(v) => *v != 0,
                    _ => section.open,
                };
            }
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
    fn toggles_sections() {
        let sections = [AccordionSection::new("Основное", "Первый текст"), AccordionSection::open("Дополнительно", "Второй текст")];
        let mut accordion = Accordion::new(Rect::new(0, 0, 40, 8), &sections);
        let mut ctx = Ctx::new();
        accordion.toggle(0, &mut ctx);
        assert!(accordion.is_open(0));
        assert!(accordion.is_open(1));
        accordion.toggle(1, &mut ctx);
        assert!(!accordion.is_open(1));
    }

    #[test]
    fn data_roundtrips() {
        let sections = [AccordionSection::open("Один", "Текст")];
        let mut accordion = Accordion::new(Rect::new(0, 0, 40, 8), &sections);
        assert_eq!(accordion.get_data(), Value::List(vec![Value::U32(1)]));
        accordion.set_data(&Value::List(vec![Value::U32(0)]));
        assert!(!accordion.is_open(0));
    }
}
