//! Правка ячейки на месте.

use crate::event::{cm, Info, Key};
use crate::view::{sf, Ctx};

use super::column::SelectionMode;
use super::grid::{Edit, Table};

impl Table {
    // --- правка ---

    pub(super) fn can_edit(&self) -> bool {
        if !self.allow_edit || self.model.row_count() == 0 || self.visible_cols().is_empty() {
            return false;
        }
        let (r, c) = self.cursor();
        self.model.editable(r, c)
    }

    pub(super) fn start_edit(&mut self, initial: Option<char>) {
        let (row, col) = self.cursor();
        let text: Vec<char> = match initial {
            Some(ch) => vec![ch],
            None => self.model.cell(row, col).chars().collect(),
        };
        let pos = text.len();
        // Столбец правки должен быть виден.
        if self.selection_mode == SelectionMode::Row {
            if let Some(v) = self.visible_cols().iter().position(|&c| c == col) {
                self.cur_vis = v;
            }
        }
        self.edit = Some(Edit { row, col, text, pos });
        self.vs.state |= sf::CURSOR_VIS;
    }

    pub(super) fn finish_edit(&mut self, commit: bool, ctx: &mut Ctx) {
        if let Some(e) = self.edit.take() {
            self.vs.state &= !sf::CURSOR_VIS;
            if commit {
                let s: String = e.text.iter().collect();
                if self.model.set_cell(e.row, e.col, &s) {
                    self.refresh();
                    ctx.message(cm::TABLE_CELL_EDITED, Info::Id(self.vs.id));
                }
            }
        }
    }

    /// Клавиши во время правки. `true` — клавиша обработана.
    pub(super) fn edit_key(&mut self, k: crate::event::KeyEvent, ctx: &mut Ctx) -> bool {
        let e = match self.edit.as_mut() {
            Some(e) => e,
            None => return false,
        };
        match (k.key, k.mods.ctrl, k.mods.alt) {
            (Key::Enter, false, false) => {
                self.finish_edit(true, ctx);
            }
            (Key::Esc, _, _) => {
                self.finish_edit(false, ctx);
            }
            (Key::Up, false, false) | (Key::Down, false, false) => {
                self.finish_edit(true, ctx);
                let d = if k.key == Key::Up { -1 } else { 1 };
                self.move_cursor(self.cur_row as i64 + d, self.cur_vis as i64, false);
            }
            (Key::Tab, false, false) | (Key::BackTab, false, false) => {
                // Tab — сохранить и выйти: дальше Tab обработает окно.
                self.finish_edit(true, ctx);
                return false;
            }
            (Key::Left, false, false) => e.pos = e.pos.saturating_sub(1),
            (Key::Right, false, false) => e.pos = (e.pos + 1).min(e.text.len()),
            (Key::Home, false, false) => e.pos = 0,
            (Key::End, false, false) => e.pos = e.text.len(),
            (Key::Backspace, false, false) => {
                if e.pos > 0 {
                    e.pos -= 1;
                    e.text.remove(e.pos);
                }
            }
            (Key::Del, false, false) => {
                if e.pos < e.text.len() {
                    e.text.remove(e.pos);
                }
            }
            (Key::Char(c), true, false) if c.eq_ignore_ascii_case(&'v') => {
                let s = ctx.clipboard.get();
                for ch in s.chars().filter(|c| *c != '\n' && *c != '\r') {
                    e.text.insert(e.pos, ch);
                    e.pos += 1;
                }
            }
            (Key::Ins, false, false) if k.mods.shift => {
                let s = ctx.clipboard.get();
                for ch in s.chars().filter(|c| *c != '\n' && *c != '\r') {
                    e.text.insert(e.pos, ch);
                    e.pos += 1;
                }
            }
            _ => match k.text_char() {
                Some(c) => {
                    e.text.insert(e.pos, c);
                    e.pos += 1;
                }
                None => return true, // прочие сочетания во время правки глотаем
            },
        }
        true
    }
}
