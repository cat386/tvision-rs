//! Ограниченная лента событий (`Timeline`) по времени.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::view::{of, Ctx, DrawCtx, Value, View, ViewState};

pub const TIMELINE_PALETTE: &[u8] = b"\x10\x11\x12\x1f";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineEntry {
    pub time: SystemTime,
    pub text: String,
}

impl TimelineEntry {
    pub fn new(time: SystemTime, text: &str) -> Self {
        TimelineEntry { time, text: text.into() }
    }

    pub fn now(text: &str) -> Self {
        TimelineEntry::new(SystemTime::now(), text)
    }
}

pub struct Timeline {
    pub vs: ViewState,
    entries: VecDeque<TimelineEntry>,
    max_entries: usize,
    top: usize,
    selected: usize,
}

impl Timeline {
    pub fn new(bounds: Rect, max_entries: usize) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Timeline { vs, entries: VecDeque::new(), max_entries: max_entries.max(1), top: 0, selected: 0 }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = &TimelineEntry> {
        self.entries.iter()
    }

    pub fn entry(&self, index: usize) -> Option<&TimelineEntry> {
        self.entries.get(index)
    }

    pub fn push(&mut self, entry: TimelineEntry) {
        self.entries.push_back(entry);
        while self.entries.len() > self.max_entries {
            self.entries.pop_front();
        }
        if !self.entries.is_empty() {
            self.selected = self.entries.len().saturating_sub(1);
            self.keep_selected_visible();
        }
    }

    pub fn push_text(&mut self, text: &str) {
        self.push(TimelineEntry::now(text));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.top = 0;
        self.selected = 0;
    }

    pub fn selected(&self) -> Option<usize> {
        (!self.entries.is_empty()).then_some(self.selected)
    }

    pub fn selected_entry(&self) -> Option<&TimelineEntry> {
        (!self.entries.is_empty()).then(|| self.entries.get(self.selected)).flatten()
    }

    fn keep_selected_visible(&mut self) {
        let page = self.vs.size.y.max(1) as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + page {
            self.top = self.selected.saturating_sub(page - 1);
        }
        self.top = self.top.min(self.entries.len().saturating_sub(page));
    }

    fn move_selected(&mut self, delta: i32) {
        if self.entries.is_empty() {
            return;
        }
        let next = (self.selected as i32 + delta).clamp(0, self.entries.len() as i32 - 1);
        self.selected = next as usize;
        self.keep_selected_visible();
    }

    fn activate(&mut self, ctx: &mut Ctx) {
        if let Some(index) = self.selected() {
            ctx.message(cm::TIMELINE_SELECTED, Info::Progress { id: self.vs.id, value: index as i64 });
        }
    }

    fn time_text(time: SystemTime) -> String {
        let date = crate::platform::time::local(time);
        format!("{:02}:{:02}:{:02}", date.hour, date.minute, date.second)
    }
}

impl View for Timeline {
    fn size_hint(&self) -> Option<Point> {
        let width = self.entries.iter().map(|entry| 10 + crate::text::str_width(&entry.text)).max().unwrap_or(20) as i32;
        Some(Point::new(width, self.entries.len().clamp(3, 20) as i32))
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
        let line = dc.color(3);
        let mut b = DrawBuffer::new(width);
        for row in 0..height {
            b.move_char(0, ' ', normal, width);
            let index = self.top + row;
            if let Some(entry) = self.entries.get(index) {
                let attr = if index == self.selected && self.vs.is_focused() { selected } else { normal };
                b.move_str(0, "│", line);
                b.move_str(2, &Self::time_text(entry.time), line);
                b.move_str(11, &entry.text, attr);
            }
            dc.write_line(0, row as i32, self.vs.size.x, 1, &b);
            b.move_char(0, ' ', normal, width);
        }
    }

    fn palette(&self) -> &'static [u8] {
        TIMELINE_PALETTE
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
                    Key::End => self.selected = self.entries.len().saturating_sub(1),
                    Key::Enter | Key::Char(' ') => {
                        self.activate(ctx);
                        ev.clear();
                        return;
                    }
                    _ => return,
                }
                self.keep_selected_visible();
                ev.clear();
            }
            Event::MouseDown(m) => {
                let y = self.vs.make_local(m.pos).y;
                let index = self.top.saturating_add(y.max(0) as usize);
                if index < self.entries.len() {
                    self.selected = index;
                    if m.double {
                        self.activate(ctx);
                    }
                }
                ev.clear();
            }
            _ => {}
        }
    }

    fn get_data(&self) -> Value {
        let values = self
            .entries
            .iter()
            .map(|entry| {
                let secs = entry.time.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_else(|e| -(e.duration().as_secs() as i64));
                Value::Str(format!("{secs}\n{}", entry.text))
            })
            .collect();
        Value::List(values)
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::List(values) = value {
            self.clear();
            for value in values {
                if let Value::Str(text) = value {
                    let mut parts = text.splitn(2, '\n');
                    let secs = parts.next().and_then(|s| s.parse::<i64>().ok());
                    let text = parts.next().unwrap_or("");
                    if let Some(secs) = secs {
                        let time = if secs >= 0 {
                            UNIX_EPOCH.checked_add(std::time::Duration::from_secs(secs as u64))
                        } else {
                            UNIX_EPOCH.checked_sub(std::time::Duration::from_secs(secs.unsigned_abs()))
                        };
                        if let Some(time) = time {
                            self.push(TimelineEntry::new(time, text));
                        }
                    }
                }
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
    fn limits_entries_and_keeps_latest_selected() {
        let mut timeline = Timeline::new(Rect::new(0, 0, 40, 8), 2);
        timeline.push_text("первое");
        timeline.push_text("второе");
        timeline.push_text("третье");
        assert_eq!(timeline.len(), 2);
        assert_eq!(timeline.selected(), Some(1));
        assert_eq!(timeline.entry(0).map(|e| e.text.as_str()), Some("второе"));
    }

    #[test]
    fn data_roundtrips() {
        let mut timeline = Timeline::new(Rect::new(0, 0, 40, 8), 10);
        let time = UNIX_EPOCH.checked_add(std::time::Duration::from_secs(1709296440)).unwrap();
        timeline.push(TimelineEntry::new(time, "событие"));
        let mut restored = Timeline::new(Rect::new(0, 0, 40, 8), 10);
        restored.set_data(&timeline.get_data());
        assert_eq!(restored.entry(0).unwrap().text, "событие");
    }
}
