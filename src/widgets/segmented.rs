//! Сегментированный переключатель (`SegmentedControl`).
//!
//! Используется для выбора одного режима из компактного списка:
//! например, День/Неделя/Месяц или Список/Таблица/Дерево.
//! Изменение рассылается командой [`cm::SEGMENT_CHANGED`].

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::{str_width, to_upper};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};

pub const SEGMENTED_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub title: String,
    pub enabled: bool,
}

impl Segment {
    pub fn new(title: &str) -> Self {
        Segment { title: title.into(), enabled: true }
    }

    pub fn disabled(title: &str) -> Self {
        Segment { title: title.into(), enabled: false }
    }
}

pub struct SegmentedControl {
    pub vs: ViewState,
    segments: Vec<Segment>,
    selected: usize,
}

impl SegmentedControl {
    pub fn new(bounds: Rect, segments: &[Segment]) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let segments = segments.to_vec();
        let selected = segments.iter().position(|s| s.enabled).unwrap_or(0);
        SegmentedControl { vs, segments, selected }
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    pub fn set_segments(&mut self, segments: &[Segment]) {
        self.segments = segments.to_vec();
        self.selected = self.selected.min(self.segments.len().saturating_sub(1));
        if self.segments.get(self.selected).is_none_or(|s| !s.enabled) {
            self.selected = self.segments.iter().position(|s| s.enabled).unwrap_or(0);
        }
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn set_selected(&mut self, index: usize) {
        if let Some(s) = self.segments.get(index) {
            if s.enabled {
                self.selected = index;
            }
        }
    }

    pub fn change_selected(&mut self, index: usize, ctx: &mut Ctx) {
        if self.vs.is_disabled() {
            return;
        }
        if let Some(s) = self.segments.get(index) {
            if s.enabled && index != self.selected {
                self.selected = index;
                ctx.message(cm::SEGMENT_CHANGED, Info::Progress { id: self.vs.id, value: index as i64 });
            }
        }
    }

    fn move_selected(&mut self, dir: i32, ctx: &mut Ctx) {
        if self.segments.is_empty() {
            return;
        }
        let mut index = self.selected as i32;
        for _ in 0..self.segments.len() {
            index = (index + dir).rem_euclid(self.segments.len() as i32);
            if self.segments[index as usize].enabled {
                self.change_selected(index as usize, ctx);
                return;
            }
        }
    }

    fn layout(&self) -> Vec<(i32, i32, usize)> {
        let mut out = Vec::new();
        let mut x = 0i32;
        for (i, segment) in self.segments.iter().enumerate() {
            let width = str_width(&segment.title) as i32 + 2;
            let end = x + width;
            if end > self.vs.size.x {
                break;
            }
            out.push((x, end, i));
            x = end;
        }
        out
    }

    fn segment_at(&self, x: i32) -> Option<usize> {
        self.layout().into_iter().find(|&(from, to, _)| x >= from && x < to).map(|(_, _, i)| i)
    }
}

impl View for SegmentedControl {
    fn size_hint(&self) -> Option<Point> {
        let width: i32 = self.segments.iter().map(|s| str_width(&s.title) as i32 + 2).sum();
        Some(Point::new(width.max(8), 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let normal = dc.color(1);
        let selected = dc.color(2);
        let disabled = dc.color(4);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', normal, w);
        for (from, to, i) in self.layout() {
            if from < 0 || to > w as i32 {
                continue;
            }
            let segment = &self.segments[i];
            let attr = if !segment.enabled {
                disabled
            } else if i == self.selected && self.vs.is_focused() {
                selected
            } else if i == self.selected {
                dc.color(3)
            } else {
                normal
            };
            b.move_char(from as usize, ' ', attr, (to - from) as usize);
            let title_width = str_width(&segment.title) as i32;
            let start = from + ((to - from - title_width) / 2).max(0);
            b.move_str(start as usize, &segment.title, attr);
            if to < w as i32 {
                b.move_char(to as usize - 1, '│', attr, 1);
            }
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        SEGMENTED_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.vs.is_disabled() {
            return;
        }
        match ev {
            Event::MouseDown(m) => {
                let x = self.vs.make_local(m.pos).x;
                if let Some(index) = self.segment_at(x) {
                    self.change_selected(index, ctx);
                }
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() && k.mods == Mods::NONE => {
                match k.key {
                    Key::Left | Key::Up => self.move_selected(-1, ctx),
                    Key::Right | Key::Down => self.move_selected(1, ctx),
                    Key::Home => {
                        if let Some(index) = self.segments.iter().position(|s| s.enabled) {
                            self.change_selected(index, ctx);
                        }
                    }
                    Key::End => {
                        if let Some(index) = self.segments.iter().rposition(|s| s.enabled) {
                            self.change_selected(index, ctx);
                        }
                    }
                    Key::Char(c) => {
                        let c = to_upper(c);
                        if let Some(index) =
                            self.segments.iter().position(|s| s.enabled && s.title.chars().next().is_some_and(|first| to_upper(first) == c))
                        {
                            self.change_selected(index, ctx);
                        }
                    }
                    _ => return,
                }
                ev.clear();
            }
            _ => {}
        }
    }

    fn get_data(&self) -> Value {
        Value::U32(self.selected as u32)
    }

    fn set_data(&mut self, value: &Value) {
        match value {
            Value::U32(v) => self.set_selected(*v as usize),
            Value::Int(v) if *v >= 0 => self.set_selected(*v as usize),
            _ => {}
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
    fn keyboard_moves_between_enabled_segments() {
        let segments = [Segment::new("День"), Segment::disabled("Неделя"), Segment::new("Месяц")];
        let mut control = SegmentedControl::new(Rect::new(0, 0, 30, 1), &segments);
        let mut ctx = Ctx::new();
        control.change_selected(2, &mut ctx);
        assert_eq!(control.selected(), 2);
        control.move_selected(-1, &mut ctx);
        assert_eq!(control.selected(), 0);
    }

    #[test]
    fn data_roundtrips() {
        let segments = [Segment::new("Список"), Segment::new("Таблица")];
        let mut control = SegmentedControl::new(Rect::new(0, 0, 20, 1), &segments);
        control.set_data(&Value::U32(1));
        assert_eq!(control.selected(), 1);
        assert_eq!(control.get_data(), Value::U32(1));
    }
}
