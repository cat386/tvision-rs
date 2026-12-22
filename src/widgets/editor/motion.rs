//! Экранные столбцы, движение курсора, слова, прокрутка.

use std::cmp::max;

use crate::text::{floor_boundary, grapheme_ranges, grapheme_width_chars, next_boundary, prev_boundary};
use crate::view::sf;
use crate::widgets::scrolling::keep_visible;

use super::buffer::{Editor, Pos};

impl Editor {
    // ------------------------------------------------------------------
    // Экранные столбцы
    // ------------------------------------------------------------------

    /// Экранный столбец символа `col` в строке `line` (с учётом табуляций).
    pub fn col_to_x(&self, line: usize, col: usize) -> usize {
        let mut x = 0;
        let chars = &self.lines[line];
        let col = floor_boundary(chars, col);
        for r in grapheme_ranges(chars).take_while(|r| r.start < col) {
            x += if chars[r.start] == '\t' { self.tab_width - x % self.tab_width } else { grapheme_width_chars(&chars[r]).max(1) };
        }
        x
    }

    /// Номер символа, ближайшего к экранному столбцу `x`.
    pub fn x_to_col(&self, line: usize, x: usize) -> usize {
        let mut cx = 0;
        let chars = &self.lines[line];
        for r in grapheme_ranges(chars) {
            let w = if chars[r.start] == '\t' { self.tab_width - cx % self.tab_width } else { grapheme_width_chars(&chars[r.clone()]).max(1) };
            if cx + w > x {
                return r.start;
            }
            cx += w;
        }
        self.lines[line].len()
    }

    /// Экранная ширина строки `line` целиком.
    pub(super) fn line_width(&self, line: usize) -> usize {
        self.col_to_x(line, self.lines[line].len())
    }

    /// Ширина самой длинной строки — по кешу `widths`, без прохода по тексту.
    pub(super) fn max_width(&self) -> usize {
        self.widths.iter().copied().max().unwrap_or(0)
    }

    // ------------------------------------------------------------------
    // Движение курсора
    // ------------------------------------------------------------------

    pub(super) fn is_word_char(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }

    /// Начало следующего слова (`nextWord`).
    pub(super) fn next_word(&self, p: Pos) -> Pos {
        let l = &self.lines[p.line];
        let mut c = p.col;
        if c >= l.len() {
            return if p.line + 1 < self.lines.len() { Pos::new(p.line + 1, 0) } else { p };
        }
        let mut ranges = grapheme_ranges(l).filter(|r| r.start >= p.col).peekable();
        while ranges.peek().is_some_and(|r| Self::is_word_char(l[r.start])) {
            c = ranges.next().unwrap().end;
        }
        while ranges.peek().is_some_and(|r| !Self::is_word_char(l[r.start])) {
            c = ranges.next().unwrap().end;
        }
        Pos::new(p.line, c)
    }

    /// Начало предыдущего слова (`prevWord`).
    pub(super) fn prev_word(&self, p: Pos) -> Pos {
        if p.col == 0 {
            return if p.line > 0 { Pos::new(p.line - 1, self.lines[p.line - 1].len()) } else { p };
        }
        let l = &self.lines[p.line];
        let mut c = p.col;
        let mut starts: Vec<_> = grapheme_ranges(l).take_while(|r| r.start < p.col).map(|r| r.start).collect();
        while starts.last().is_some_and(|&i| !Self::is_word_char(l[i])) {
            c = starts.pop().unwrap();
        }
        while starts.last().is_some_and(|&i| Self::is_word_char(l[i])) {
            c = starts.pop().unwrap();
        }
        Pos::new(p.line, c)
    }

    pub(super) fn char_left(&self, p: Pos) -> Pos {
        if p.col > 0 {
            Pos::new(p.line, prev_boundary(&self.lines[p.line], p.col))
        } else if p.line > 0 {
            Pos::new(p.line - 1, self.lines[p.line - 1].len())
        } else {
            p
        }
    }

    pub(super) fn char_right(&self, p: Pos) -> Pos {
        if p.col < self.lines[p.line].len() {
            Pos::new(p.line, next_boundary(&self.lines[p.line], p.col))
        } else if p.line + 1 < self.lines.len() {
            Pos::new(p.line + 1, 0)
        } else {
            p
        }
    }

    /// Вертикальное движение с сохранением желаемого столбца.
    pub(super) fn line_move(&mut self, p: Pos, dy: isize) -> Pos {
        let gx = *self.goal_x.get_or_insert(self.col_to_x(p.line, p.col));
        let line = (p.line as isize + dy).clamp(0, self.lines.len() as isize - 1) as usize;
        Pos::new(line, self.x_to_col(line, gx))
    }

    /// Переместить курсор; `select` — расширять выделение (Shift).
    pub(super) fn move_to(&mut self, p: Pos, select: bool) {
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cur);
            }
        } else {
            self.anchor = None;
        }
        let p = self.clamp(p);
        self.cur = Pos::new(p.line, floor_boundary(&self.lines[p.line], p.col));
    }

    /// Прокрутить так, чтобы курсор был виден (`trackCursor`).
    /// `center` — поставить курсор по центру экрана (после поиска).
    pub fn track_cursor(&mut self, center: bool) {
        let x = self.col_to_x(self.cur.line, self.cur.col) as i32;
        let y = self.cur.line as i32;
        let size = self.vs.size;
        if center {
            self.delta.x = max(0, x - size.x / 2).min(max(0, x - size.x + 1).max(self.delta.x.min(x)));
            self.delta.y = max(0, y - size.y / 2);
        }
        self.delta.x = keep_visible(self.delta.x, x, size.x);
        self.delta.y = keep_visible(self.delta.y, y, size.y);
        self.update_cursor();
    }

    /// Обновляет позицию экранного курсора.
    pub(super) fn update_cursor(&mut self) {
        let x = self.col_to_x(self.cur.line, self.cur.col) as i32 - self.delta.x;
        let y = self.cur.line as i32 - self.delta.y;
        self.vs.set_cursor(x, y);
        if self.overwrite {
            self.vs.state |= sf::CURSOR_INS;
        } else {
            self.vs.state &= !sf::CURSOR_INS;
        }
    }

    /// Прокрутка к позиции (`scrollTo`) без перемещения курсора.
    pub fn scroll_to(&mut self, x: i32, y: i32) {
        let max_y = max(0, self.lines.len() as i32 - self.vs.size.y);
        self.delta.x = x.max(0);
        self.delta.y = y.clamp(0, max_y.max(0));
        self.update_cursor();
    }
}
