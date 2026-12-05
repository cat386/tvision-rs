//! Экранные столбцы, движение курсора, слова, прокрутка.

use std::cmp::max;

use crate::text::char_width;
use crate::view::sf;

use super::buffer::{Editor, Pos, TAB_SIZE};

impl Editor {
    // ------------------------------------------------------------------
    // Экранные столбцы
    // ------------------------------------------------------------------

    /// Экранный столбец символа `col` в строке `line` (с учётом табуляций).
    pub fn col_to_x(&self, line: usize, col: usize) -> usize {
        let mut x = 0;
        for &c in self.lines[line].iter().take(col) {
            x += if c == '\t' { TAB_SIZE - x % TAB_SIZE } else { char_width(c).max(1) };
        }
        x
    }

    /// Номер символа, ближайшего к экранному столбцу `x`.
    pub fn x_to_col(&self, line: usize, x: usize) -> usize {
        let mut cx = 0;
        for (i, &c) in self.lines[line].iter().enumerate() {
            let w = if c == '\t' { TAB_SIZE - cx % TAB_SIZE } else { char_width(c).max(1) };
            if cx + w > x {
                return i;
            }
            cx += w;
        }
        self.lines[line].len()
    }

    pub(super) fn max_width(&self) -> usize {
        (0..self.lines.len()).map(|l| self.col_to_x(l, self.lines[l].len())).max().unwrap_or(0)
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
        while c < l.len() && Self::is_word_char(l[c]) {
            c += 1;
        }
        while c < l.len() && !Self::is_word_char(l[c]) {
            c += 1;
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
        while c > 0 && !Self::is_word_char(l[c - 1]) {
            c -= 1;
        }
        while c > 0 && Self::is_word_char(l[c - 1]) {
            c -= 1;
        }
        Pos::new(p.line, c)
    }

    pub(super) fn char_left(&self, p: Pos) -> Pos {
        if p.col > 0 {
            Pos::new(p.line, p.col - 1)
        } else if p.line > 0 {
            Pos::new(p.line - 1, self.lines[p.line - 1].len())
        } else {
            p
        }
    }

    pub(super) fn char_right(&self, p: Pos) -> Pos {
        if p.col < self.lines[p.line].len() {
            Pos::new(p.line, p.col + 1)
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
        self.cur = self.clamp(p);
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
        if x < self.delta.x {
            self.delta.x = x;
        } else if x >= self.delta.x + size.x {
            self.delta.x = x - size.x + 1;
        }
        if y < self.delta.y {
            self.delta.y = y;
        } else if y >= self.delta.y + size.y {
            self.delta.y = y - size.y + 1;
        }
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
