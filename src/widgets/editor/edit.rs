//! Правка текста: низкоуровневые вставка и удаление, правка с журналом
//! отмены, отмена и возврат.

use std::cmp::{max, min};

use super::buffer::{Edit, Editor, Pos, UndoRec};
use super::file::MAX_UNDO;

impl Editor {
    // ------------------------------------------------------------------
    // Низкоуровневая правка (без журнала отмены)
    // ------------------------------------------------------------------

    /// Вставляет текст в позицию, возвращает позицию после вставки.
    fn raw_insert(&mut self, at: Pos, text: &str) -> Pos {
        let at = self.clamp(at);
        self.text_changed(at.line);
        let tail: Vec<char> = self.lines[at.line].split_off(at.col);
        let mut line = at.line;
        let mut parts = text.split('\n');
        if let Some(first) = parts.next() {
            self.lines[line].extend(first.chars().filter(|&c| c != '\r'));
        }
        for part in parts {
            line += 1;
            self.lines.insert(line, part.chars().filter(|&c| c != '\r').collect());
        }
        let col = self.lines[line].len();
        self.lines[line].extend(tail);
        if line == at.line {
            self.widths[line] = self.line_width(line);
        } else {
            let widths: Vec<usize> = (at.line..=line).map(|l| self.line_width(l)).collect();
            self.widths.splice(at.line..=at.line, widths);
        }
        Pos::new(line, col)
    }

    /// Удаляет текст между позициями, возвращает удалённое.
    fn raw_delete(&mut self, a: Pos, b: Pos) -> String {
        let (a, b) = (self.clamp(min(a, b)), self.clamp(max(a, b)));
        self.text_changed(a.line);
        let removed = self.text_range(a, b);
        let tail: Vec<char> = self.lines[b.line][b.col..].to_vec();
        self.lines[a.line].truncate(a.col);
        self.lines[a.line].extend(tail);
        if b.line > a.line {
            self.lines.drain(a.line + 1..=b.line);
            self.widths.drain(a.line + 1..=b.line);
        }
        self.widths[a.line] = self.line_width(a.line);
        removed
    }

    /// Позиция после текста `text`, вставленного в `at`.
    fn end_of(at: Pos, text: &str) -> Pos {
        let n = text.matches('\n').count();
        if n == 0 {
            Pos::new(at.line, at.col + text.chars().count())
        } else {
            Pos::new(at.line + n, text.rsplit('\n').next().unwrap().chars().count())
        }
    }

    // ------------------------------------------------------------------
    // Правка с журналом отмены
    // ------------------------------------------------------------------

    fn push_undo(&mut self, edit: Edit, cursor_before: Pos, typing: bool) {
        self.modified = true;
        self.redo.clear();
        if !self.can_undo {
            return;
        }
        // Набор подряд идущих символов — одна запись отмены.
        if typing {
            if let Some(last) = self.undo.last_mut() {
                if last.typing {
                    if let (Some(Edit::Insert { at, text }), Edit::Insert { at: nat, text: ntext }) = (last.edits.last_mut(), &edit) {
                        if Self::end_of(*at, text) == *nat && !ntext.contains('\n') {
                            text.push_str(ntext);
                            return;
                        }
                    }
                }
            }
        }
        self.undo.push(UndoRec { edits: vec![edit], cursor_before, typing });
        self.undo_serial += 1;
        // История отмены не растёт бесконечно: самые старые записи уходят.
        if self.undo.len() > MAX_UNDO {
            let extra = self.undo.len() - MAX_UNDO;
            self.undo.drain(..extra);
        }
    }

    /// Вставить текст на место курсора, заменив выделение (`insertText`).
    pub fn insert_text(&mut self, text: &str, select: bool) {
        let before = self.cur;
        let serial = self.undo_serial;
        let replaced = self.selection().is_some();
        if replaced {
            self.delete_select();
        }
        let at = self.cur;
        let end = self.raw_insert(at, text);
        self.push_undo(Edit::Insert { at, text: text.replace('\r', "") }, before, false);
        // Замена выделения (вставка поверх) — одна запись отмены, как в
        // `TEditor`: удаление и вставка отменяются вместе.
        if replaced && self.undo_serial == serial + 2 && self.undo.len() >= 2 {
            let ins = self.undo.pop().unwrap();
            if let Some(del) = self.undo.last_mut() {
                del.edits.extend(ins.edits);
            }
        }
        if let Some(r) = self.undo.last_mut() {
            r.typing = false;
        }
        if select {
            self.set_select(at, end);
        } else {
            self.anchor = None;
            self.cur = Pos::new(end.line, crate::text::ceil_boundary(&self.lines[end.line], end.col));
        }
        self.goal_x = None;
    }

    /// Удалить выделение (`deleteSelect`).
    pub fn delete_select(&mut self) {
        if let Some((a, b)) = self.selection() {
            let before = self.cur;
            let text = self.raw_delete(a, b);
            self.push_undo(Edit::Delete { at: a, text }, before, false);
            self.cur = Pos::new(a.line, crate::text::floor_boundary(&self.lines[a.line], a.col));
            self.anchor = None;
        }
    }

    /// Удалить диапазон (`deleteRange`).
    pub(super) fn delete_range(&mut self, a: Pos, b: Pos) {
        if a == b {
            return;
        }
        let (a, b) = (min(a, b), max(a, b));
        let before = self.cur;
        let text = self.raw_delete(a, b);
        self.push_undo(Edit::Delete { at: a, text }, before, false);
        self.cur = Pos::new(a.line, crate::text::floor_boundary(&self.lines[a.line], a.col));
        self.anchor = None;
        self.goal_x = None;
    }

    /// Набор одного символа (с учётом режима замены).
    pub(super) fn type_char(&mut self, c: char) {
        let before = self.cur;
        let replace = self.overwrite
            && self.cur.col < self.lines[self.cur.line].len()
            && !crate::text::attaches_to_previous(&self.lines[self.cur.line][..self.cur.col], c);
        let mut tmp = [0u8; 4];
        let s = c.encode_utf8(&mut tmp);
        if self.selection().is_some() || replace {
            if self.selection().is_none() {
                self.set_select(self.cur, self.char_right(self.cur));
            }
            let serial = self.undo_serial;
            self.insert_text(s, false);
            if self.undo_serial != serial {
                if let Some(rec) = self.undo.last_mut() {
                    rec.cursor_before = before;
                }
            }
            return;
        }
        let at = self.cur;
        self.cur = self.raw_insert(at, s);
        self.push_undo(Edit::Insert { at, text: s.to_string() }, before, !self.overwrite);
        self.cur.col = crate::text::ceil_boundary(&self.lines[self.cur.line], self.cur.col);
        self.anchor = None;
        self.goal_x = None;
    }

    /// Новая строка с автоотступом (`newLine`).
    pub(super) fn new_line(&mut self) {
        let indent: String = if self.auto_indent {
            self.lines[self.cur.line].iter().take_while(|c| **c == ' ' || **c == '\t').take(self.cur.col).collect()
        } else {
            String::new()
        };
        self.insert_text(&format!("\n{}", indent), false);
    }

    /// Отмена (`undo`).
    pub fn undo(&mut self) {
        if let Some(rec) = self.undo.pop() {
            for e in rec.edits.iter().rev() {
                match e {
                    Edit::Insert { at, text } => {
                        let end = Self::end_of(*at, text);
                        self.raw_delete(*at, end);
                    }
                    Edit::Delete { at, text } => {
                        self.raw_insert(*at, text);
                    }
                }
            }
            self.cur = self.clamp(rec.cursor_before);
            self.anchor = None;
            self.redo.push(rec);
            self.modified = true;
        }
    }

    /// Повтор отменённой правки.
    pub fn redo(&mut self) {
        if let Some(rec) = self.redo.pop() {
            let mut cur = rec.cursor_before;
            for e in rec.edits.iter() {
                match e {
                    Edit::Insert { at, text } => cur = self.raw_insert(*at, text),
                    Edit::Delete { at, text } => {
                        let end = Self::end_of(*at, text);
                        self.raw_delete(*at, end);
                        cur = *at;
                    }
                }
            }
            self.cur = self.clamp(cur);
            self.anchor = None;
            let mut rec = rec;
            rec.typing = false;
            self.undo.push(rec);
            self.modified = true;
        }
    }
}
