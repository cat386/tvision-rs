//! Шестнадцатеричный просмотр (`HexView`): байты файла в три колонки —
//! смещение, байты в шестнадцатеричном виде и те же байты как текст.
//!
//! ```text
//! 00000000  50 4B 03 04 14 00 00 00  08 00 21 57 79 5A 00 00  PK........!WyZ..
//! 00000010  00 00 00 00 00 00 00 00  0B 00 00 00 52 45 41 44  ............READ
//! ```
//!
//! Число байт в строке подбирается по ширине (32, 16, 8 или 4), его можно
//! задать и явно. Непечатаемые байты в текстовой колонке показаны точкой.
//!
//! Клавиши: стрелки, PgUp / PgDn, Home / End (начало и конец строки),
//! Ctrl+Home / Ctrl+End (начало и конец данных). Щелчок мышью ставит
//! курсор на байт — в шестнадцатеричной колонке или в текстовой.
//!
//! В режиме правки ([`HexView::editable`]) в шестнадцатеричной колонке
//! набирают цифры `0-9 A-F` (по полубайту), в текстовой — символы ASCII.
//! Изменённые байты выделяются цветом.

use std::collections::BTreeSet;

use crate::drawbuf::DrawBuffer;
use crate::event::{Event, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, View, ViewId, ViewState};
use crate::widgets::Scroller;

/// Палитра (индексы палитры окна): 1 — байты, 2 — курсор, 3 — смещения,
/// 4 — изменённые байты.
pub const HEX_VIEW_PALETTE: &[u8] = b"\x06\x07\x01\x03";

/// Шестнадцатеричный просмотр и правка байтов.
pub struct HexView {
    pub vs: ViewState,
    data: Vec<u8>,
    /// Прокрутка: `delta.y` — первая видимая строка.
    pub scroller: Scroller,
    cursor: usize,
    /// Курсор в текстовой колонке (а не в шестнадцатеричной).
    ascii_side: bool,
    /// Следующая цифра — младший полубайт.
    low_nibble: bool,
    /// Можно ли менять байты.
    pub editable: bool,
    /// Байтов в строке; `None` — по ширине.
    pub bytes_per_row: Option<usize>,
    modified: BTreeSet<usize>,
}

impl HexView {
    /// Просмотр байтов; `v_scroll` — вертикальная полоса прокрутки.
    pub fn new(bounds: Rect, data: Vec<u8>, v_scroll: Option<ViewId>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let mut h = HexView {
            vs,
            data,
            scroller: Scroller::new(None, v_scroll),
            cursor: 0,
            ascii_side: false,
            low_nibble: false,
            editable: false,
            bytes_per_row: None,
            modified: BTreeSet::new(),
        };
        h.update_limit();
        h
    }

    /// Разрешить правку.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    /// Задать число байт в строке.
    pub fn with_row(mut self, n: usize) -> Self {
        self.bytes_per_row = Some(n.max(1));
        self.update_limit();
        self
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Новые данные (курсор — в начало, отметки изменений сбрасываются).
    pub fn set_bytes(&mut self, data: Vec<u8>) {
        self.data = data;
        self.cursor = 0;
        self.modified.clear();
        self.scroller.delta = Point::default();
        self.update_limit();
    }

    /// Смещение байта под курсором.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Были ли изменения.
    pub fn is_modified(&self) -> bool {
        !self.modified.is_empty()
    }

    /// Смещения изменённых байтов.
    pub fn modified(&self) -> impl Iterator<Item = usize> + '_ {
        self.modified.iter().copied()
    }

    /// Перейти к смещению.
    pub fn goto(&mut self, offset: usize) {
        self.cursor = offset.min(self.data.len().saturating_sub(1));
        self.low_nibble = false;
        self.keep_visible();
    }

    /// Байтов в строке при текущей ширине.
    pub fn row_len(&self) -> usize {
        if let Some(n) = self.bytes_per_row {
            return n;
        }
        let w = self.vs.size.x.max(0) as usize;
        [32, 16, 8, 4].into_iter().find(|&n| Self::line_width(n) <= w).unwrap_or(4)
    }

    /// Ширина строки при `n` байтах в строке.
    fn line_width(n: usize) -> usize {
        Self::ascii_x(n) + n
    }

    /// Колонка `i`-го байта строки в шестнадцатеричной части.
    fn hex_x(i: usize) -> usize {
        10 + 3 * i + i / 8
    }

    /// Начало текстовой колонки.
    fn ascii_x(n: usize) -> usize {
        10 + 3 * n + n.saturating_sub(1) / 8 + 1
    }

    fn rows(&self) -> usize {
        self.data.len().div_ceil(self.row_len()).max(1)
    }

    fn update_limit(&mut self) {
        let size = self.vs.size;
        self.scroller.set_limit(size.x, self.rows() as i32, size);
    }

    /// Прокрутить так, чтобы строка курсора была видна.
    fn keep_visible(&mut self) {
        let row = (self.cursor / self.row_len()) as i32;
        let h = self.vs.size.y.max(1);
        let mut top = self.scroller.delta.y;
        if row < top {
            top = row;
        } else if row >= top + h {
            top = row - h + 1;
        }
        let size = self.vs.size;
        self.scroller.scroll_to(0, top, size);
    }

    /// Текст строки `row` (смещение, байты, текст).
    pub fn line_text(&self, row: usize) -> String {
        let n = self.row_len();
        let start = row * n;
        let mut s = format!("{:08X}  ", start);
        for i in 0..n {
            if i > 0 && i % 8 == 0 {
                s.push(' ');
            }
            match self.data.get(start + i) {
                Some(b) => s.push_str(&format!("{:02X} ", b)),
                None => s.push_str("   "),
            }
        }
        s.push(' ');
        for i in 0..n {
            match self.data.get(start + i) {
                Some(&b) if (0x20..0x7F).contains(&b) => s.push(b as char),
                Some(_) => s.push('.'),
                None => s.push(' '),
            }
        }
        s
    }

    /// Байт под точкой `p` (координаты представления) и колонка: `true` — текстовая.
    fn byte_at(&self, p: Point) -> Option<(usize, bool)> {
        let n = self.row_len();
        let row = (p.y + self.scroller.delta.y).max(0) as usize;
        let x = usize::try_from(p.x).ok()?;
        let ax = Self::ascii_x(n);
        let (i, ascii) =
            if x >= ax && x < ax + n { (x - ax, true) } else { ((0..n).find(|&i| x >= Self::hex_x(i) && x < Self::hex_x(i) + 3)?, false) };
        let off = row * n + i;
        (off < self.data.len()).then_some((off, ascii))
    }

    /// Записать байт (в режиме правки).
    fn put(&mut self, off: usize, b: u8) {
        if self.data[off] != b {
            self.data[off] = b;
            self.modified.insert(off);
        }
    }

    /// Ввод символа в режиме правки. Возвращает `true`, если принят.
    fn type_char(&mut self, c: char) -> bool {
        if !self.editable || self.data.is_empty() {
            return false;
        }
        let off = self.cursor;
        if self.ascii_side {
            if !c.is_ascii() || c.is_ascii_control() {
                return false;
            }
            self.put(off, c as u8);
            self.goto(off + 1);
            return true;
        }
        let Some(v) = c.to_digit(16) else { return false };
        let old = self.data[off];
        if self.low_nibble {
            self.put(off, (old & 0xF0) | v as u8);
            self.goto(off + 1);
        } else {
            self.put(off, (old & 0x0F) | ((v as u8) << 4));
            self.low_nibble = true;
        }
        true
    }
}

impl View for HexView {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let (normal, cur, offs, changed) = (dc.color(1), dc.color(2), dc.color(3), dc.color(4));
        let w = self.vs.size.x.max(0) as usize;
        let n = self.row_len();
        let ax = Self::ascii_x(n);
        for y in 0..self.vs.size.y {
            let row = (self.scroller.delta.y + y) as usize;
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', normal, w);
            if row < self.rows() {
                b.move_str_limited(0, &self.line_text(row), normal, w);
                for x in 0..8.min(w) {
                    b.put_attribute(x, offs);
                }
                for i in 0..n {
                    let off = row * n + i;
                    if off >= self.data.len() {
                        break;
                    }
                    let attr = if off == self.cursor && self.vs.is_focused() {
                        cur
                    } else if self.modified.contains(&off) {
                        changed
                    } else {
                        continue;
                    };
                    for x in Self::hex_x(i)..Self::hex_x(i) + 2 {
                        if x < w {
                            b.put_attribute(x, attr);
                        }
                    }
                    if ax + i < w {
                        b.put_attribute(ax + i, attr);
                    }
                }
            }
            dc.write_line(0, y, self.vs.size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        HEX_VIEW_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let size = self.vs.size;
        // Полоса прокрутки и колесо — через общий движок (клавиши — ниже).
        self.scroller.handle(ev, size, false);
        let n = self.row_len();
        let len = self.data.len();
        match ev {
            Event::MouseDown(m) => {
                let p = self.vs.make_local(m.pos);
                if let Some((off, ascii)) = self.byte_at(p) {
                    self.ascii_side = ascii;
                    self.goto(off);
                }
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() && len > 0 => {
                let c = self.cursor;
                let page = n * (size.y.max(2) - 1) as usize;
                let target = match (k.key, k.mods) {
                    (Key::Left, Mods::NONE) => Some(c.saturating_sub(1)),
                    (Key::Right, Mods::NONE) => Some(c + 1),
                    (Key::Up, Mods::NONE) => Some(c.saturating_sub(n).min(c)),
                    (Key::Down, Mods::NONE) => Some(if c + n < len { c + n } else { c }),
                    (Key::PgUp, Mods::NONE) => Some(c.saturating_sub(page)),
                    (Key::PgDn, Mods::NONE) => Some((c + page).min(len - 1)),
                    (Key::Home, Mods::NONE) => Some(c - c % n),
                    (Key::End, Mods::NONE) => Some((c - c % n + n - 1).min(len - 1)),
                    (Key::Home, Mods::CTRL) => Some(0),
                    (Key::End, Mods::CTRL) => Some(len - 1),
                    (Key::Char(ch), m) if m == Mods::NONE || m == Mods::SHIFT => {
                        if self.type_char(ch) {
                            ev.clear();
                        }
                        None
                    }
                    _ => None,
                };
                if let Some(t) = target {
                    self.goto(t);
                    ev.clear();
                }
            }
            _ => {}
        }
        self.scroller.sync(size, ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.update_limit();
        self.keep_visible();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::KeyEvent;
    use crate::view::sf;

    fn key(h: &mut HexView, ctx: &mut Ctx, k: Key, m: Mods) {
        h.handle_event(&mut Event::KeyDown(KeyEvent::new(k, m)), ctx);
    }

    #[test]
    fn layout_and_lines() {
        let h = HexView::new(Rect::new(0, 0, 80, 5), b"Hello, world!\n\x00\x01\xFFxyz".to_vec(), None);
        assert_eq!(h.row_len(), 16);
        assert_eq!(HexView::line_width(16), 76);
        assert_eq!(h.line_text(0), "00000000  48 65 6C 6C 6F 2C 20 77  6F 72 6C 64 21 0A 00 01  Hello, world!...");
        let l1 = h.line_text(1);
        assert!(l1.starts_with("00000010  FF 78 79 7A    "));
        assert_eq!(l1.chars().count(), 76);
        assert_eq!(&l1[HexView::ascii_x(16)..], ".xyz            ");
        let h = HexView::new(Rect::new(0, 0, 50, 5), vec![0; 100], None);
        assert_eq!(h.row_len(), 8);
        assert_eq!(h.byte_at(Point::new(13, 1)), Some((9, false)));
        assert_eq!(h.byte_at(Point::new(HexView::ascii_x(8) as i32 + 2, 0)), Some((2, true)));
    }

    #[test]
    fn navigate_and_edit() {
        let mut ctx = Ctx::new();
        let mut h = HexView::new(Rect::new(0, 0, 80, 2), vec![0u8; 64], None).editable();
        h.vs.state |= sf::SELECTED | sf::FOCUSED;
        key(&mut h, &mut ctx, Key::Down, Mods::NONE);
        key(&mut h, &mut ctx, Key::Down, Mods::NONE);
        assert_eq!(h.cursor(), 32);
        assert_eq!(h.scroller.delta.y, 1, "прокрутка за курсором");
        key(&mut h, &mut ctx, Key::End, Mods::NONE);
        assert_eq!(h.cursor(), 47);
        key(&mut h, &mut ctx, Key::Home, Mods::CTRL);
        for c in "4a".chars() {
            key(&mut h, &mut ctx, Key::Char(c), Mods::NONE);
        }
        assert_eq!(h.data()[0], 0x4A);
        assert_eq!(h.cursor(), 1);
        h.ascii_side = true;
        key(&mut h, &mut ctx, Key::Char('Z'), Mods::SHIFT);
        assert_eq!(h.data()[1], b'Z');
        assert_eq!(h.modified().collect::<Vec<_>>(), vec![0, 1]);
        key(&mut h, &mut ctx, Key::End, Mods::CTRL);
        assert_eq!(h.cursor(), 63);
    }
}
