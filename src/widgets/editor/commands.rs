//! Поиск и замена, выполнение команд редактора и их коды `ec`.

use std::cmp::max;

use crate::event::cm;
use crate::geometry::{Point, Rect};
use crate::locale::tr;
use crate::view::{of, Ctx};
use crate::widgets::msgbox::{build_message_box, mf};

use super::buffer::{ef, tag, Editor, Pos};
use super::dialogs::{find_dialog, replace_dialog};

impl Editor {
    // ------------------------------------------------------------------
    // Поиск и замена
    // ------------------------------------------------------------------

    /// Поиск строки от курсора вперёд (`search`). При успехе выделяет найденное.
    pub fn search(&mut self, what: &str, flags: u16) -> bool {
        if what.is_empty() {
            return false;
        }
        let case = flags & ef::CASE_SENSITIVE != 0;
        let norm = |c: char| if case { c } else { crate::text::to_upper(c) };
        let pat: Vec<char> = what.chars().map(norm).collect();
        // Поиск в пределах строки (шаблон без перевода строки).
        let start = self.selection().map(|(_, b)| b).unwrap_or(self.cur);
        for line in start.line..self.lines.len() {
            let l: Vec<char> = self.lines[line].iter().map(|&c| norm(c)).collect();
            let from = if line == start.line { start.col } else { 0 };
            if l.len() < pat.len() {
                continue;
            }
            let mut i = from;
            while i + pat.len() <= l.len() {
                if l[i..i + pat.len()] == pat[..] {
                    let whole_ok = flags & ef::WHOLE_WORDS_ONLY == 0
                        || ((i == 0 || !Self::is_word_char(l[i - 1])) && (i + pat.len() == l.len() || !Self::is_word_char(l[i + pat.len()])));
                    if whole_ok {
                        self.set_select(Pos::new(line, i), Pos::new(line, i + pat.len()));
                        self.track_cursor(true);
                        return true;
                    }
                }
                i += 1;
            }
        }
        false
    }

    /// Поиск/замена по текущим настройкам (`doSearchReplace`).
    /// Если нужен вопрос «Заменить?», открывает окно и продолжит в `exec_result`.
    pub(super) fn do_search_replace(&mut self, ctx: &mut Ctx) {
        loop {
            if !self.search(&self.find_str.clone(), self.editor_flags) {
                if self.editor_flags & (ef::REPLACE_ALL | ef::DO_REPLACE) != (ef::REPLACE_ALL | ef::DO_REPLACE) {
                    let d = build_message_box(Rect::new(0, 0, 40, 9), tr("\x03Search string not found."), mf::ERROR | mf::OK_BUTTON);
                    ctx.exec(Box::new(d), Some(self.vs.id), tag::INFO);
                }
                return;
            }
            if self.read_only || self.editor_flags & ef::DO_REPLACE == 0 {
                return;
            }
            if self.editor_flags & ef::PROMPT_ON_REPLACE != 0 {
                let mut d = build_message_box(Rect::new(0, 0, 40, 9), tr("\x03Replace this occurrence?"), mf::YES_NO_CANCEL | mf::INFORMATION);
                // Окно вопроса не должно закрывать найденный текст (как `replacePrompt`).
                d.win.group.vs.options &= !of::CENTERED;
                let cy = self.vs.cursor.y;
                let y = if cy < self.vs.size.y / 2 { 14 } else { 1 };
                d.win.group.vs.origin = Point::new(10, y);
                ctx.exec(Box::new(d), Some(self.vs.id), tag::PROMPT);
                return;
            }
            let r = self.replace_str.clone();
            self.insert_text(&r, false);
            self.track_cursor(false);
            if self.editor_flags & ef::REPLACE_ALL == 0 {
                return;
            }
        }
    }

    // ------------------------------------------------------------------
    // Команды
    // ------------------------------------------------------------------

    /// Выполняет команду редактора. Возвращает `true`, если команда известна.
    pub(super) fn command(&mut self, c: u16, select: bool, ctx: &mut Ctx) -> bool {
        if self.read_only
            && matches!(
                c,
                ec::NEW_LINE
                    | ec::BACK_SPACE
                    | ec::DEL_CHAR
                    | ec::DEL_WORD
                    | ec::DEL_WORD_LEFT
                    | ec::DEL_START
                    | ec::DEL_END
                    | ec::DEL_LINE
                    | cm::UNDO
                    | cm::REDO
                    | cm::CUT
                    | cm::PASTE
                    | cm::CLEAR
                    | cm::REPLACE
            )
        {
            return true;
        }
        let p = self.cur;
        let page = max(1, self.vs.size.y - 1) as isize;
        match c {
            ec::CHAR_LEFT => {
                let np = if !select && self.selection().is_some() { self.selection().unwrap().0 } else { self.char_left(p) };
                self.goal_x = None;
                self.move_to(np, select);
            }
            ec::CHAR_RIGHT => {
                let np = if !select && self.selection().is_some() { self.selection().unwrap().1 } else { self.char_right(p) };
                self.goal_x = None;
                self.move_to(np, select);
            }
            ec::WORD_LEFT => {
                self.goal_x = None;
                let np = self.prev_word(p);
                self.move_to(np, select);
            }
            ec::WORD_RIGHT => {
                self.goal_x = None;
                let np = self.next_word(p);
                self.move_to(np, select);
            }
            ec::LINE_START => {
                self.goal_x = None;
                self.move_to(Pos::new(p.line, 0), select);
            }
            ec::LINE_END => {
                self.goal_x = None;
                self.move_to(Pos::new(p.line, self.lines[p.line].len()), select);
            }
            ec::LINE_UP => {
                let np = self.line_move(p, -1);
                self.move_to(np, select);
            }
            ec::LINE_DOWN => {
                let np = self.line_move(p, 1);
                self.move_to(np, select);
            }
            ec::PAGE_UP => {
                let np = self.line_move(p, -page);
                self.delta.y = max(0, self.delta.y - page as i32);
                self.move_to(np, select);
            }
            ec::PAGE_DOWN => {
                let np = self.line_move(p, page);
                self.delta.y += page as i32;
                self.move_to(np, select);
            }
            ec::TEXT_START => {
                self.goal_x = None;
                self.move_to(Pos::new(0, 0), select);
            }
            ec::TEXT_END => {
                self.goal_x = None;
                let l = self.lines.len() - 1;
                self.move_to(Pos::new(l, self.lines[l].len()), select);
            }
            ec::NEW_LINE => self.new_line(),
            ec::BACK_SPACE => {
                if self.selection().is_some() {
                    self.delete_select();
                } else {
                    let a = self.char_left(p);
                    self.delete_range(a, p);
                }
            }
            ec::DEL_CHAR => {
                if self.selection().is_some() {
                    self.delete_select();
                } else {
                    let b = self.char_right(p);
                    self.delete_range(p, b);
                }
            }
            ec::DEL_WORD => {
                if self.selection().is_some() {
                    self.delete_select();
                } else {
                    let b = self.next_word(p);
                    self.delete_range(p, b);
                }
            }
            ec::DEL_WORD_LEFT => {
                let a = self.prev_word(p);
                self.delete_range(a, p);
            }
            ec::DEL_START => self.delete_range(Pos::new(p.line, 0), p),
            ec::DEL_END => {
                let e = Pos::new(p.line, self.lines[p.line].len());
                self.delete_range(p, e);
            }
            ec::DEL_LINE => {
                let a = Pos::new(p.line, 0);
                let b = if p.line + 1 < self.lines.len() { Pos::new(p.line + 1, 0) } else { Pos::new(p.line, self.lines[p.line].len()) };
                self.delete_range(a, b);
            }
            ec::INS_MODE => self.overwrite = !self.overwrite,
            ec::INDENT_MODE => self.auto_indent = !self.auto_indent,
            ec::START_SELECT => self.anchor = Some(self.cur),
            ec::HIDE_SELECT => self.anchor = None,
            cm::SELECT_ALL => {
                let l = self.lines.len() - 1;
                self.set_select(Pos::new(0, 0), Pos::new(l, self.lines[l].len()));
            }
            cm::UNDO => self.undo(),
            cm::REDO => self.redo(),
            cm::CUT => {
                if self.selection().is_some() {
                    ctx.clipboard.set(&self.selected_text());
                    self.delete_select();
                }
            }
            cm::COPY => {
                if self.selection().is_some() {
                    ctx.clipboard.set(&self.selected_text());
                }
            }
            cm::PASTE => {
                let s = ctx.clipboard.get();
                if !s.is_empty() {
                    self.insert_text(&s, false);
                }
            }
            cm::CLEAR => self.delete_select(),
            cm::FIND => {
                let d = find_dialog(&self.find_str, self.editor_flags);
                ctx.exec(Box::new(d), Some(self.vs.id), tag::FIND);
            }
            cm::REPLACE => {
                let d = replace_dialog(&self.find_str, &self.replace_str, self.editor_flags);
                ctx.exec(Box::new(d), Some(self.vs.id), tag::REPLACE);
            }
            cm::SEARCH_AGAIN => self.do_search_replace(ctx),
            _ => return false,
        }
        self.track_cursor(false);
        true
    }
}

/// Внутренние команды редактора (`cmCharLeft` ... `cmDelWordLeft`).
pub mod ec {
    pub const CHAR_LEFT: u16 = 500;
    pub const CHAR_RIGHT: u16 = 501;
    pub const WORD_LEFT: u16 = 502;
    pub const WORD_RIGHT: u16 = 503;
    pub const LINE_START: u16 = 504;
    pub const LINE_END: u16 = 505;
    pub const LINE_UP: u16 = 506;
    pub const LINE_DOWN: u16 = 507;
    pub const PAGE_UP: u16 = 508;
    pub const PAGE_DOWN: u16 = 509;
    pub const TEXT_START: u16 = 510;
    pub const TEXT_END: u16 = 511;
    pub const NEW_LINE: u16 = 512;
    pub const BACK_SPACE: u16 = 513;
    pub const DEL_CHAR: u16 = 514;
    pub const DEL_WORD: u16 = 515;
    pub const DEL_START: u16 = 516;
    pub const DEL_END: u16 = 517;
    pub const DEL_LINE: u16 = 518;
    pub const INS_MODE: u16 = 519;
    pub const START_SELECT: u16 = 520;
    pub const HIDE_SELECT: u16 = 521;
    pub const INDENT_MODE: u16 = 522;
    pub const DEL_WORD_LEFT: u16 = 525;
}
