use super::parser::Parser;
use crate::{
    color::{self, Attr},
    Cell, Point, ScreenBuffer,
};
use std::{collections::VecDeque, io};

struct Saved {
    buffer: ScreenBuffer,
    cursor: Point,
    attr: Attr,
    top: usize,
    bottom: usize,
}

/// VT-экран с ограниченной историей. OSC/DCS не исполняются в хосте.
pub struct TerminalScreen {
    pub(super) buffer: ScreenBuffer,
    pub(super) cursor: Point,
    pub(super) attr: Attr,
    saved_cursor: Point,
    pub(super) top: usize,
    pub(super) bottom: usize,
    alternate: Option<Saved>,
    history: VecDeque<(Vec<Cell>, usize)>,
    history_bytes: usize,
    history_limit: usize,
    parser: Parser,
    last: Option<Point>,
    last_boundary: crate::text::GraphemeBoundary,
    pending_wrap: bool,
    pub(super) wrap: bool,
    pub(super) visible_cursor: bool,
    pub(super) app_cursor: bool,
    pub(super) paste: bool,
    pub(super) mouse: u16,
    pub(super) sgr_mouse: bool,
    pub(super) focus_report: bool,
    pub(super) inverse: bool,
    pub(super) conceal: bool,
    pub(super) g0: bool,
    pub(super) g1: bool,
    shift: bool,
    replies: Vec<Vec<u8>>,
    /// Черновик для продолжения графемы: переиспользуется, чтобы не
    /// выделять новую строку на каждый комбинирующий символ.
    cluster: String,
}

impl TerminalScreen {
    pub fn new(size: Point, scrollback_lines: usize) -> io::Result<Self> {
        super::valid_size(size)?;
        Ok(Self {
            buffer: ScreenBuffer::new(size.x as usize, size.y as usize),
            cursor: Point::default(),
            attr: 7,
            saved_cursor: Point::default(),
            top: 0,
            bottom: size.y as usize,
            alternate: None,
            history: VecDeque::new(),
            history_bytes: 0,
            history_limit: scrollback_lines.min(10000),
            parser: Parser::default(),
            last: None,
            last_boundary: Default::default(),
            pending_wrap: false,
            wrap: true,
            visible_cursor: true,
            app_cursor: false,
            paste: false,
            mouse: 0,
            sgr_mouse: false,
            focus_report: false,
            inverse: false,
            conceal: false,
            g0: false,
            g1: false,
            shift: false,
            replies: Vec::new(),
            cluster: String::new(),
        })
    }
    pub fn screen(&self) -> &ScreenBuffer {
        &self.buffer
    }
    pub fn cursor(&self) -> Point {
        self.cursor
    }
    pub fn cursor_visible(&self) -> bool {
        self.visible_cursor
    }
    pub fn application_cursor(&self) -> bool {
        self.app_cursor
    }
    pub fn bracketed_paste(&self) -> bool {
        self.paste
    }
    pub fn mouse_tracking(&self) -> u16 {
        self.mouse
    }
    pub fn sgr_mouse(&self) -> bool {
        self.sgr_mouse
    }
    pub fn focus_reporting(&self) -> bool {
        self.focus_report
    }
    pub fn scrollback_len(&self) -> usize {
        self.history.len()
    }
    pub fn scrollback_line(&self, line: usize) -> Option<&[Cell]> {
        self.history.get(line).map(|(l, _)| l.as_slice())
    }
    pub fn take_replies(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.replies)
    }
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut parser = std::mem::take(&mut self.parser);
        parser.feed(self, bytes);
        self.parser = parser;
    }
    pub fn resize(&mut self, size: Point) -> io::Result<()> {
        super::valid_size(size)?;
        if self.buffer.width == size.x as usize && self.buffer.height == size.y as usize {
            return Ok(());
        }
        self.buffer = resized(&self.buffer, size);
        if let Some(saved) = &mut self.alternate {
            saved.buffer = resized(&saved.buffer, size);
            saved.cursor.x = saved.cursor.x.min(size.x - 1);
            saved.cursor.y = saved.cursor.y.min(size.y - 1);
            saved.top = 0;
            saved.bottom = size.y as usize;
        }
        self.top = 0;
        self.bottom = size.y as usize;
        self.position(self.cursor.x as usize, self.cursor.y as usize);
        Ok(())
    }
    pub(super) fn reset(&mut self) {
        let size = Point::new(self.buffer.width as i32, self.buffer.height as i32);
        *self = Self::new(size, self.history_limit).expect("уже проверенный размер");
    }
    pub(super) fn reply(&mut self, text: Vec<u8>) {
        if self.replies.len() < 32 {
            self.replies.push(text);
        }
    }
    pub(super) fn clear_history(&mut self) {
        self.history.clear();
        self.history_bytes = 0;
    }
    pub(super) fn position(&mut self, x: usize, y: usize) {
        self.cursor = Point::new(x.min(self.buffer.width - 1) as i32, y.min(self.buffer.height - 1) as i32);
        self.pending_wrap = false;
        self.last = None;
    }
    pub(super) fn save_cursor(&mut self) {
        self.saved_cursor = self.cursor;
    }
    pub(super) fn restore_cursor(&mut self) {
        self.position(self.saved_cursor.x as usize, self.saved_cursor.y as usize);
    }
    pub(super) fn set_alternate(&mut self, enable: bool) {
        if enable && self.alternate.is_none() {
            let blank = ScreenBuffer::new(self.buffer.width, self.buffer.height);
            self.alternate = Some(Saved {
                buffer: std::mem::replace(&mut self.buffer, blank),
                cursor: self.cursor,
                attr: self.attr,
                top: self.top,
                bottom: self.bottom,
            });
            self.top = 0;
            self.bottom = self.buffer.height;
            self.position(0, 0);
        } else if !enable {
            if let Some(saved) = self.alternate.take() {
                self.buffer = saved.buffer;
                self.attr = saved.attr;
                self.top = saved.top;
                self.bottom = saved.bottom;
                self.position(saved.cursor.x as usize, saved.cursor.y as usize);
            }
        }
    }
    fn effective_attr(&self) -> Attr {
        let mut attr = self.attr;
        let fg = crate::theme::Color::fg_of(attr);
        let bg = crate::theme::Color::bg_of(attr);
        if self.inverse {
            attr = crate::theme::make_attr(bg, fg) | (self.attr & color::TEXT_STYLES);
        }
        if self.conceal {
            attr = crate::theme::make_attr(crate::theme::Color::bg_of(attr), crate::theme::Color::bg_of(attr)) | (attr & color::TEXT_STYLES);
        }
        attr
    }
    pub(super) fn erase(&mut self, y: usize, from: usize, to: usize) {
        let to = to.min(self.buffer.width);
        let from = from.min(to);
        if from == to {
            return;
        }
        let attr = self.effective_attr();
        if self.buffer.get(from, y).is_wide_tail() && from > 0 {
            *self.buffer.get_mut(from - 1, y) = Cell::new(' ', attr);
        }
        if to < self.buffer.width && self.buffer.get(to, y).is_wide_tail() {
            *self.buffer.get_mut(to, y) = Cell::new(' ', attr);
        }
        for x in from..to {
            *self.buffer.get_mut(x, y) = Cell::new(' ', attr);
        }
        self.last = None;
    }
    pub(super) fn scroll(&mut self, up: bool, count: usize) {
        let width = self.buffer.width;
        let attr = self.effective_attr();
        for _ in 0..count.min(self.bottom - self.top) {
            let record = up && self.top == 0 && self.bottom == self.buffer.height && self.alternate.is_none() && self.history_limit > 0;
            let history_row = if up && self.top == 0 && self.bottom == self.buffer.height && self.bottom > 1 {
                // Drain сдвигает оставшиеся клетки одним перемещением и
                // переносит владение графемами в историю без клонирования Arc.
                let first = self.buffer.cells.drain(..width);
                let row = if record {
                    Some(first.collect::<Vec<_>>())
                } else {
                    drop(first);
                    None
                };
                self.buffer.cells.resize_with(width * self.buffer.height, || Cell::new(' ', attr));
                row
            } else {
                let row = record.then(|| self.buffer.cells[..width].to_vec());
                let region = &mut self.buffer.cells[self.top * width..self.bottom * width];
                if up {
                    region.rotate_left(width);
                } else {
                    region.rotate_right(width);
                }
                let blank = if up { self.bottom - 1 } else { self.top };
                for cell in &mut self.buffer.cells[blank * width..(blank + 1) * width] {
                    *cell = Cell::new(' ', attr);
                }
                row
            };
            if let Some(row) = history_row {
                let bytes = row.iter().map(|c| std::mem::size_of::<Cell>() + c.grapheme.as_ref().map_or(0, |g| g.len())).sum::<usize>();
                self.history.push_back((row, bytes));
                self.history_bytes += bytes;
                while self.history.len() > self.history_limit || self.history_bytes > 4 * 1024 * 1024 {
                    if let Some((_, n)) = self.history.pop_front() {
                        self.history_bytes -= n;
                    }
                }
            }
        }
        self.last = None;
    }
    pub(super) fn line_feed(&mut self) {
        self.last = None;
        if self.cursor.y as usize == self.bottom - 1 {
            self.scroll(true, 1);
        } else {
            self.cursor.y = (self.cursor.y + 1).min(self.buffer.height as i32 - 1);
        }
        self.pending_wrap = false;
    }
    pub(super) fn reverse_index(&mut self) {
        if self.cursor.y as usize == self.top {
            self.scroll(false, 1);
        } else {
            self.cursor.y = (self.cursor.y - 1).max(0);
        }
        self.last = None;
        self.pending_wrap = false;
    }
    pub(super) fn control(&mut self, byte: u8) {
        match byte {
            b'\n' | 0x0b | 0x0c => self.line_feed(),
            b'\r' => self.position(0, self.cursor.y as usize),
            8 => self.position(self.cursor.x.saturating_sub(1).max(0) as usize, self.cursor.y as usize),
            b'\t' => self.position(((self.cursor.x as usize / 8) + 1) * 8, self.cursor.y as usize),
            0x0e => self.shift = true,
            0x0f => self.shift = false,
            _ => {}
        }
    }
    pub(super) fn print(&mut self, mut c: char) {
        if c.is_control() {
            return;
        }
        if if self.shift { self.g1 } else { self.g0 } {
            c = match c {
                'q' => '─',
                'x' => '│',
                'j' => '┘',
                'k' => '┐',
                'l' => '┌',
                'm' => '└',
                'n' => '┼',
                't' => '├',
                'u' => '┤',
                'v' => '┴',
                'w' => '┬',
                _ => c,
            };
        }
        if let Some(p) = self.last {
            if !self.last_boundary.push(c) {
                let old = self.buffer.get(p.x as usize, p.y as usize);
                let len = old.grapheme.as_ref().map_or_else(|| old.ch.len_utf8(), |g| g.len());
                // Лимит защищает от бесконечного потока combining marks.
                if len + c.len_utf8() > 4096 {
                    return;
                }
                let mut text = std::mem::take(&mut self.cluster);
                text.clear();
                match old.grapheme.as_deref() {
                    Some(g) => text.push_str(g),
                    None => text.push(old.ch),
                }
                text.push(c);
                let attr = old.attr;
                let width = old.width().max(1);
                self.erase(p.y as usize, p.x as usize, p.x as usize + width);
                self.position(p.x as usize, p.y as usize);
                self.put_cluster(&text, attr);
                self.cluster = text;
                return;
            }
        }
        self.last_boundary = Default::default();
        self.last_boundary.push(c);
        let mut bytes = [0; 4];
        let text = c.encode_utf8(&mut bytes);
        self.put_cluster(text, self.effective_attr());
    }
    fn put_cluster(&mut self, text: &str, attr: Attr) {
        let mut width = crate::text::grapheme_width(text);
        if width == 0 {
            return;
        }
        if self.pending_wrap && self.wrap {
            self.cursor.x = 0;
            self.line_feed();
        }
        self.pending_wrap = false;
        if self.cursor.x as usize + width > self.buffer.width && self.wrap && self.buffer.width > 1 {
            self.cursor.x = 0;
            self.line_feed();
        }
        let text = if width > self.buffer.width || self.cursor.x as usize + width > self.buffer.width {
            width = 1;
            "�"
        } else {
            text
        };
        let (x, y) = (self.cursor.x as usize, self.cursor.y as usize);
        self.erase(y, x, x + width);
        *self.buffer.get_mut(x, y) = Cell::from_grapheme(text, attr);
        if width == 2 {
            *self.buffer.get_mut(x + 1, y) = Cell::new('\0', attr);
        }
        self.last = Some(Point::new(x as i32, y as i32));
        let next = x + width;
        self.cursor.x = next.min(self.buffer.width - 1) as i32;
        self.pending_wrap = next >= self.buffer.width && self.wrap;
    }
    pub(super) fn edit_chars(&mut self, insert: bool, count: usize) {
        let width = self.buffer.width;
        let x = self.cursor.x as usize;
        let y = self.cursor.y as usize;
        let count = count.min(width - x);
        let row = &mut self.buffer.cells[y * width..(y + 1) * width];
        if insert {
            row[x..].rotate_right(count);
        } else {
            row[x..].rotate_left(count);
        }
        let attr = self.attr;
        let blanks = if insert { x..x + count } else { width - count..width };
        for i in blanks {
            row[i] = Cell::new(' ', attr);
        }
        for i in 0..width {
            if (row[i].is_wide_tail() && (i == 0 || row[i - 1].width() != 2))
                || (row[i].width() == 2 && (i + 1 == width || !row[i + 1].is_wide_tail()))
            {
                row[i] = Cell::new(' ', attr);
            }
        }
        self.last = None;
        self.pending_wrap = false;
    }
}

fn resized(old: &ScreenBuffer, size: Point) -> ScreenBuffer {
    let mut out = ScreenBuffer::new(size.x as usize, size.y as usize);
    for y in 0..old.height.min(out.height) {
        for x in 0..old.width.min(out.width) {
            let c = old.get(x, y);
            *out.get_mut(x, y) = if c.width() == 2 && x + 1 >= size.x as usize { Cell::new(' ', c.attr) } else { c };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Независимая модель: сдвигает клетки по одной, не используя rotate/drain.
    fn reference(t: &mut TerminalScreen, up: bool, count: usize) {
        let width = t.buffer.width;
        let attr = t.effective_attr();
        for _ in 0..count.min(t.bottom - t.top) {
            if up && t.top == 0 && t.bottom == t.buffer.height && t.alternate.is_none() && t.history_limit > 0 {
                let row = t.buffer.cells[..width].to_vec();
                let bytes = row.iter().map(|c| std::mem::size_of::<Cell>() + c.grapheme.as_ref().map_or(0, |g| g.len())).sum();
                t.history.push_back((row, bytes));
                t.history_bytes += bytes;
                while t.history.len() > t.history_limit || t.history_bytes > 4 * 1024 * 1024 {
                    let (_, bytes) = t.history.pop_front().unwrap();
                    t.history_bytes -= bytes;
                }
            }
            if up {
                for y in t.top..t.bottom - 1 {
                    for x in 0..width {
                        *t.buffer.get_mut(x, y) = t.buffer.get(x, y + 1);
                    }
                }
            } else {
                for y in (t.top + 1..t.bottom).rev() {
                    for x in 0..width {
                        *t.buffer.get_mut(x, y) = t.buffer.get(x, y - 1);
                    }
                }
            }
            let y = if up { t.bottom - 1 } else { t.top };
            for x in 0..width {
                *t.buffer.get_mut(x, y) = Cell::new(' ', attr);
            }
        }
        t.last = None;
    }

    fn seeded(size: Point, limit: usize, alternate: bool) -> TerminalScreen {
        let mut t = TerminalScreen::new(size, limit).unwrap();
        t.set_alternate(alternate);
        t.attr = color::rgb(0x123456, 0xabcdef) | color::UNDERLINE;
        t.inverse = true;
        for y in 0..size.y as usize {
            let mut x = 0;
            while x < size.x as usize {
                let wide = x % 4 == 0 && x + 1 < size.x as usize;
                *t.buffer.get_mut(x, y) = Cell::from_grapheme(if wide { "👩🏽‍💻" } else { "е\u{301}" }, t.attr + y as u64);
                if wide {
                    *t.buffer.get_mut(x + 1, y) = Cell::new('\0', t.attr + y as u64);
                }
                x += if wide { 2 } else { 1 };
            }
        }
        t.last = Some(Point::default());
        t
    }

    #[test]
    fn scroll_matches_reference() {
        for size in [Point::new(1, 1), Point::new(3, 2), Point::new(8, 4)] {
            for limit in [0, 2, 2000] {
                for alternate in [false, true] {
                    for up in [false, true] {
                        for partial in [0, 1, 2] {
                            for count in [0, 1, 2, size.y as usize + 1] {
                                let mut actual = seeded(size, limit, alternate);
                                let mut expected = seeded(size, limit, alternate);
                                if partial == 1 && size.y > 2 {
                                    actual.top = 1;
                                    expected.top = 1;
                                }
                                if partial == 2 && size.y > 2 {
                                    actual.bottom -= 1;
                                    expected.bottom -= 1;
                                }
                                actual.scroll(up, count);
                                reference(&mut expected, up, count);
                                assert_eq!(actual.buffer, expected.buffer, "{size:?} {limit} {alternate} {up} {partial} {count}");
                                assert_eq!(actual.history, expected.history);
                                assert_eq!(actual.history_bytes, expected.history_bytes);
                                assert_eq!(actual.last, expected.last);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scroll_preserves_history_byte_limit_with_shared_graphemes() {
        let size = Point::new(64, 20);
        let mut actual = seeded(size, 2000, false);
        let mut expected = seeded(size, 2000, false);
        let cluster = Cell::from_grapheme(&format!("e{}", "\u{301}".repeat(2000)), 7);
        actual.buffer.cells.fill(cluster.clone());
        expected.buffer.cells.fill(cluster);
        actual.scroll(true, 20);
        reference(&mut expected, true, 20);
        assert_eq!(actual.buffer, expected.buffer);
        assert_eq!(actual.history, expected.history);
        assert_eq!(actual.history_bytes, expected.history_bytes);
        assert!(actual.history_bytes <= 4 * 1024 * 1024);
        assert!(actual.history.len() < 20);
    }
}
