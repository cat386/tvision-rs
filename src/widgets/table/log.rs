//! Ограниченный структурированный журнал поверх обычного Table.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::time::SystemTime;

use super::{SelectionMode, Table, TableColumn, TableModel};
use crate::layout::SizePolicy;
use crate::{cm, Ctx, DrawCtx, Event, Info, Key, Rect, Value, View, ViewId};

/// Минимальная важность отображаемых записей.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace,
    Debug,
    #[default]
    Info,
    Warning,
    Error,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warning => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Снимок записи; сообщение сохраняется без преобразования.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub time: SystemTime,
    pub level: LogLevel,
    pub message: String,
    sequence: u64,
}

struct LogState {
    entries: VecDeque<LogEntry>,
    visible: VecDeque<u64>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    min_level: LogLevel,
    query: String,
    next_sequence: u64,
}

impl LogState {
    fn entry(&self, sequence: u64) -> Option<&LogEntry> {
        let index = usize::try_from(sequence.wrapping_sub(self.entries.front()?.sequence)).ok()?;
        self.entries.get(index)
    }

    fn accepts(&self, entry: &LogEntry) -> bool {
        entry.level >= self.min_level && (self.query.is_empty() || entry.message.to_lowercase().contains(&self.query))
    }

    fn rebuild(&mut self) {
        self.visible = self.entries.iter().filter(|entry| self.accepts(entry)).map(|entry| entry.sequence).collect();
    }
}

#[derive(Clone)]
struct LogRows(Rc<RefCell<LogState>>);

impl TableModel for LogRows {
    fn row_count(&self) -> usize {
        self.0.borrow().visible.len()
    }
    fn col_count(&self) -> usize {
        3
    }
    fn header(&self, col: usize) -> String {
        ["Time", "Level", "Message"].get(col).unwrap_or(&"").to_string()
    }
    fn cell(&self, row: usize, col: usize) -> String {
        let state = self.0.borrow();
        let Some(entry) = state.visible.get(row).and_then(|&id| state.entry(id)) else { return String::new() };
        match col {
            0 => {
                let time = crate::platform::time::local(entry.time);
                format!("{:02}:{:02}:{:02}", time.hour, time.minute, time.second)
            }
            1 => entry.level.as_str().to_owned(),
            2 => entry.message.escape_debug().to_string(),
            _ => String::new(),
        }
    }
}

/// Журнал с пределом числа записей и суммарного размера сообщений.
///
/// Записи добавляются в UI-потоке. Для фоновых источников передавайте
/// сообщения приложению через канал. Не заменяйте встроенную модель Table.
pub struct LogView {
    pub table: Table,
    model: LogRows,
    follow: bool,
}

impl LogView {
    pub fn new(bounds: Rect, v_scroll: Option<ViewId>, h_scroll: Option<ViewId>, max_entries: usize, max_bytes: usize) -> Self {
        let state = LogState {
            entries: VecDeque::new(),
            visible: VecDeque::new(),
            bytes: 0,
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
            min_level: LogLevel::Trace,
            query: String::new(),
            next_sequence: 0,
        };
        let model = LogRows(Rc::new(RefCell::new(state)));
        let mut table = Table::new(bounds, Box::new(model.clone()), v_scroll, h_scroll)
            .selection(SelectionMode::Row)
            .multi_select(true)
            .sortable(false)
            .frozen(2);
        table.set_columns(vec![TableColumn::new(8), TableColumn::new(7), TableColumn::new(60)]);
        Self { table, model, follow: true }
    }

    pub fn len(&self) -> usize {
        self.model.0.borrow().entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn visible_len(&self) -> usize {
        self.model.row_count()
    }
    pub fn retained_bytes(&self) -> usize {
        self.model.0.borrow().bytes
    }
    pub fn min_level(&self) -> LogLevel {
        self.model.0.borrow().min_level
    }
    pub fn follow(&self) -> bool {
        self.follow
    }

    /// Копия записи по номеру видимой строки, включая полный исходный текст.
    pub fn entry(&self, row: usize) -> Option<LogEntry> {
        let state = self.model.0.borrow();
        state.visible.get(row).and_then(|&id| state.entry(id)).cloned()
    }

    fn anchors(&self) -> (Option<u64>, Vec<u64>) {
        let state = self.model.0.borrow();
        let cursor = state.visible.get(self.table.cursor().0).copied();
        let selected = self.table.selected_rows().into_iter().filter_map(|row| state.visible.get(row).copied()).collect();
        (cursor, selected)
    }

    fn restore(&mut self, cursor: Option<u64>, selected: Vec<u64>) {
        self.table.refresh();
        self.table.anchor = None;
        let state = self.model.0.borrow();
        let row = if self.follow {
            state.visible.len().saturating_sub(1)
        } else {
            cursor.and_then(|id| state.visible.iter().position(|&seq| seq == id)).unwrap_or(0)
        };
        let selected: HashSet<_> = selected.into_iter().collect();
        let rows: Vec<_> = if selected.is_empty() {
            Vec::new()
        } else {
            state.visible.iter().enumerate().filter(|(_, id)| selected.contains(id)).map(|(row, _)| row).collect()
        };
        self.table.set_cursor(row, self.table.cursor().1);
        self.table.select_rows(&rows);
    }

    /// false: сообщение больше лимита байтов, журнал не изменился.
    pub fn push(&mut self, level: LogLevel, message: &str) -> bool {
        self.push_at(SystemTime::now(), level, message)
    }

    pub fn push_at(&mut self, time: SystemTime, level: LogLevel, message: &str) -> bool {
        if message.len() > self.model.0.borrow().max_bytes {
            return false;
        }
        let (cursor, selected) = self.anchors();
        {
            let mut state = self.model.0.borrow_mut();
            while state.entries.len() >= state.max_entries || state.bytes > state.max_bytes - message.len() {
                let old = state.entries.pop_front().unwrap();
                state.bytes -= old.message.len();
            }
            while state.visible.front().is_some_and(|&id| state.entry(id).is_none()) {
                state.visible.pop_front();
            }
            let sequence = state.next_sequence;
            state.next_sequence = sequence.wrapping_add(1);
            let entry = LogEntry { time, level, message: message.to_owned(), sequence };
            if state.accepts(&entry) {
                state.visible.push_back(sequence);
            }
            state.bytes += message.len();
            state.entries.push_back(entry);
        }
        self.restore(cursor, selected);
        true
    }

    pub fn set_min_level(&mut self, level: LogLevel) {
        let (cursor, selected) = self.anchors();
        {
            let mut state = self.model.0.borrow_mut();
            state.min_level = level;
            state.rebuild();
        }
        self.restore(cursor, selected);
    }

    /// Поиск подстроки в исходных сообщениях без учёта регистра.
    pub fn set_filter(&mut self, query: &str) {
        let (cursor, selected) = self.anchors();
        {
            let mut state = self.model.0.borrow_mut();
            state.query = query.to_lowercase();
            state.rebuild();
        }
        self.restore(cursor, selected);
    }

    pub fn set_follow(&mut self, follow: bool) {
        let (cursor, selected) = self.anchors();
        self.follow = follow;
        self.restore(cursor, selected);
    }

    /// Удалить записи; фильтр, минимальный уровень и режим следования сохраняются.
    pub fn clear(&mut self) {
        {
            let mut state = self.model.0.borrow_mut();
            state.entries.clear();
            state.visible.clear();
            state.bytes = 0;
        }
        self.restore(None, Vec::new());
    }

    /// После программных изменений: обновить полосы через контекст элемента.
    /// Для вызова из AppHandler используйте Group::call_on.
    pub fn sync(&mut self, ctx: &mut Ctx) {
        self.table.sync_scroll(ctx);
    }
}

impl View for LogView {
    crate::impl_view_basics_field!(table);
    fn size_policy(&self) -> SizePolicy {
        self.table.size_policy()
    }
    fn draw(&self, dc: &mut DrawCtx) {
        self.table.draw(dc);
    }
    fn set_state(&mut self, flag: u16, enable: bool) {
        self.table.set_state(flag, enable);
    }
    fn change_bounds(&mut self, bounds: Rect) {
        self.table.change_bounds(bounds);
    }
    fn has_data(&self) -> bool {
        self.table.has_data()
    }
    fn get_data(&self) -> Value {
        self.table.get_data()
    }
    fn set_data(&mut self, value: &Value) {
        self.table.set_data(value);
    }

    fn handle_event(&mut self, event: &mut Event, ctx: &mut Ctx) {
        let browsing = match &*event {
            Event::KeyDown(key) => {
                self.table.vs.is_focused()
                    && !key.mods.alt
                    && (matches!(key.key, Key::Up | Key::Down | Key::PgUp | Key::PgDn) || (key.mods.ctrl && matches!(key.key, Key::Home | Key::End)))
            }
            Event::MouseWheel(mouse) => !mouse.mods.shift,
            Event::MouseDown(mouse) => {
                let local = self.table.vs.make_local(mouse.pos);
                self.table.vs.extent().contains(local) && self.table.hit(local).0.is_some_and(|row| row < self.visible_len())
            }
            Event::Broadcast(message) if message.command == cm::SCROLL_BAR_CHANGED => {
                matches!(&message.info, Info::Scroll { id, .. } if Some(*id) == self.table.v_scroll)
            }
            _ => false,
        };
        self.table.handle_event(event, ctx);
        if browsing {
            self.follow = self.visible_len() == 0 || self.table.cursor().0 == self.visible_len() - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_wrap_keeps_filtered_entries_addressable() {
        let mut log = LogView::new(Rect::new(0, 0, 50, 10), None, None, 2, 100);
        log.model.0.borrow_mut().next_sequence = u64::MAX;
        log.push(LogLevel::Info, "last id");
        log.push(LogLevel::Error, "wrapped id");
        assert_eq!(log.entry(1).unwrap().message, "wrapped id");
        log.set_min_level(LogLevel::Error);
        log.set_follow(false);
        log.push(LogLevel::Info, "hidden");
        assert_eq!((log.len(), log.visible_len()), (2, 1));
        assert_eq!(log.entry(0).unwrap().message, "wrapped id");
    }
}
