//! Клавиши и мышь: таблицы клавиш WordStar, обработка событий,
//! связь с полосами прокрутки и индикатором, состояние команд.

use std::cmp::max;

use crate::event::{cm, Event, Info, Key, KeyEvent, Mods};
use crate::geometry::Point;
use crate::view::{default_handle_event, Ctx, View};
use crate::widgets::scrolling::{changed, is_own_bar, set_scroll_bar};

use super::buffer::{ef, tag, Editor, KeyState, Pos};
use super::commands::ec;

impl Editor {
    /// Клавиша → команда по таблицам `firstKeys`/`quickKeys`/`blockKeys`.
    fn key_to_command(&mut self, k: KeyEvent) -> Option<u16> {
        let state = self.key_state;
        self.key_state = KeyState::Normal;
        let letter = match k.key {
            Key::Char(c) => Some(c.to_ascii_uppercase()),
            _ => None,
        };
        match state {
            KeyState::Quick => {
                return match letter? {
                    'A' => Some(cm::REPLACE),
                    'C' => Some(ec::TEXT_END),
                    'D' => Some(ec::LINE_END),
                    'F' => Some(cm::FIND),
                    'H' => Some(ec::DEL_START),
                    'R' => Some(ec::TEXT_START),
                    'S' => Some(ec::LINE_START),
                    'Y' => Some(ec::DEL_END),
                    _ => None,
                }
            }
            KeyState::Block => {
                return match letter? {
                    'B' => Some(ec::START_SELECT),
                    'C' => Some(cm::PASTE),
                    'H' => Some(ec::HIDE_SELECT),
                    'K' => Some(cm::COPY),
                    'Y' => Some(cm::CUT),
                    _ => None,
                }
            }
            KeyState::Normal => {}
        }
        let m = k.mods;
        let plain = !m.ctrl && !m.alt;
        if m.ctrl && !m.alt {
            if let Some(c) = letter {
                return match c {
                    'A' => Some(cm::SELECT_ALL),
                    'C' => Some(ec::PAGE_DOWN),
                    'D' => Some(ec::CHAR_RIGHT),
                    'E' => Some(ec::LINE_UP),
                    'F' => Some(ec::WORD_RIGHT),
                    'G' => Some(ec::DEL_CHAR),
                    'H' => Some(ec::BACK_SPACE),
                    'K' => {
                        self.key_state = KeyState::Block;
                        Some(0)
                    }
                    'L' => Some(cm::SEARCH_AGAIN),
                    'M' => Some(ec::NEW_LINE),
                    'O' => Some(ec::INDENT_MODE),
                    'Q' => {
                        self.key_state = KeyState::Quick;
                        Some(0)
                    }
                    'R' => Some(ec::PAGE_UP),
                    'S' => Some(ec::CHAR_LEFT),
                    'T' => Some(ec::DEL_WORD),
                    'U' | 'Z' => Some(cm::UNDO),
                    'V' => Some(ec::INS_MODE),
                    'X' => Some(ec::LINE_DOWN),
                    'Y' => Some(ec::DEL_LINE),
                    _ => None,
                };
            }
        }
        match (k.key, m.ctrl, m.alt) {
            (Key::Left, false, false) => Some(ec::CHAR_LEFT),
            (Key::Right, false, false) => Some(ec::CHAR_RIGHT),
            (Key::Left, true, false) => Some(ec::WORD_LEFT),
            (Key::Right, true, false) => Some(ec::WORD_RIGHT),
            (Key::Home, false, false) => Some(ec::LINE_START),
            (Key::End, false, false) => Some(ec::LINE_END),
            (Key::Home, true, false) => Some(ec::TEXT_START),
            (Key::End, true, false) => Some(ec::TEXT_END),
            (Key::Up, false, false) => Some(ec::LINE_UP),
            (Key::Down, false, false) => Some(ec::LINE_DOWN),
            (Key::PgUp, false, false) => Some(ec::PAGE_UP),
            (Key::PgDn, false, false) => Some(ec::PAGE_DOWN),
            (Key::Backspace, false, false) => Some(ec::BACK_SPACE),
            (Key::Backspace, _, _) => Some(ec::DEL_WORD_LEFT),
            (Key::Enter, false, false) => Some(ec::NEW_LINE),
            (Key::Del, false, false) if !m.shift => Some(ec::DEL_CHAR),
            (Key::Del, false, false) => Some(cm::CUT),
            (Key::Del, true, false) => Some(cm::CLEAR),
            (Key::Ins, false, false) if m.shift => Some(cm::PASTE),
            (Key::Ins, false, false) => Some(ec::INS_MODE),
            (Key::Ins, true, false) => Some(cm::COPY),
            _ if plain => None,
            _ => None,
        }
    }

    /// Точка мыши (координаты владельца) → позиция в тексте.
    fn pos_at(&self, mouse: Point) -> Pos {
        let p = self.vs.make_local(mouse);
        let line = (self.delta.y + p.y).clamp(0, self.lines.len() as i32 - 1) as usize;
        let x = max(0, self.delta.x + p.x) as usize;
        Pos::new(line, self.x_to_col(line, x))
    }

    /// Шлёт полосам прокрутки и индикатору актуальные значения.
    pub(super) fn sync(&mut self, ctx: &mut Ctx) {
        // Прокрутка не должна уходить за конец текста.
        let max_y = max(0, self.lines.len() as i32 - 1);
        self.delta.y = self.delta.y.clamp(0, max_y);
        self.update_cursor();
        let limit = Point::new(max(self.max_width() as i32 + 1, self.vs.size.x), self.lines.len() as i32);
        if !changed(&mut self.last_sync, (self.delta, limit, self.cur, self.modified)) {
            return;
        }
        let size = self.vs.size;
        set_scroll_bar(ctx, self.v_scroll, self.delta.y, max(0, limit.y - size.y), max(1, size.y - 1), 1);
        // По горизонтали страница — половина ширины.
        set_scroll_bar(ctx, self.h_scroll, self.delta.x, max(0, limit.x - size.x), max(1, size.x / 2), 1);
        if let Some(id) = self.indicator {
            let col = self.col_to_x(self.cur.line, self.cur.col);
            ctx.message(cm::INDICATOR_SET, Info::Indicator { id, line: self.cur.line, col, modified: self.modified });
        }
    }

    /// Общая обработка событий; `memo` — поведение `TMemo` (Tab не перехватывается).
    pub(super) fn handle_editor_event(&mut self, ev: &mut Event, ctx: &mut Ctx, memo: bool) {
        default_handle_event(&self.vs, ev, ctx);
        let id = self.vs.id;
        match ev {
            Event::MouseDown(m) => {
                let shift = m.mods.shift;
                let p = self.pos_at(m.pos);
                if m.double {
                    // Двойной щелчок — выделить слово.
                    let l = &self.lines[p.line];
                    let mut a = p.col;
                    let mut b = p.col;
                    while a > 0 && Self::is_word_char(l[crate::text::prev_boundary(l, a)]) {
                        a = crate::text::prev_boundary(l, a);
                    }
                    while b < l.len() && Self::is_word_char(l[b]) {
                        b = crate::text::next_boundary(l, b);
                    }
                    self.set_select(Pos::new(p.line, a), Pos::new(p.line, b));
                } else {
                    self.goal_x = None;
                    self.move_to(p, shift);
                    if !shift {
                        self.anchor = Some(p);
                    }
                    self.selecting = true;
                    ctx.grab_mouse(id);
                }
                self.update_cursor();
                ev.clear();
            }
            Event::MouseMove(m) | Event::MouseAuto(m) if ctx.mouse_grabbed_by(id) && self.selecting => {
                let local = self.vs.make_local(m.pos);
                // Автопрокрутка при выходе за край.
                if local.y < 0 {
                    self.delta.y = max(0, self.delta.y - 1);
                } else if local.y >= self.vs.size.y {
                    self.delta.y += 1;
                }
                if local.x < 0 {
                    self.delta.x = max(0, self.delta.x - 1);
                } else if local.x >= self.vs.size.x {
                    self.delta.x += 1;
                }
                let p = self.pos_at(m.pos);
                self.cur = p;
                self.goal_x = None;
                self.update_cursor();
                ev.clear();
            }
            Event::MouseUp(_) if ctx.mouse_grabbed_by(id) => {
                ctx.release_mouse();
                self.selecting = false;
                ev.clear();
            }
            Event::MouseWheel(m) => {
                let ny = self.delta.y + m.wheel as i32 * 3;
                self.scroll_to(self.delta.x, ny);
                ev.clear();
            }
            Event::Paste(text) if self.vs.is_focused() => {
                self.key_state = KeyState::Normal;
                let text: String =
                    text.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|&c| !c.is_control() || c == '\n' || c == '\t').collect();
                if !self.read_only && !text.is_empty() {
                    self.insert_text(&text, false);
                    self.track_cursor(false);
                }
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() => {
                let k = *k;
                if memo && (k.key == Key::Tab || k.key == Key::BackTab) && self.key_state == KeyState::Normal {
                    // В `TMemo` Tab переключает элементы диалога.
                } else if let Some(c) = self.key_to_command(k) {
                    if c != 0 {
                        // Shift + движение — выделение.
                        let select = k.mods.shift && !matches!(c, cm::PASTE | cm::CUT);
                        self.command(c, select, ctx);
                    }
                    ev.clear();
                } else if let Some(ch) = k.text_char() {
                    if !self.read_only {
                        self.type_char(ch);
                        self.track_cursor(false);
                    }
                    ev.clear();
                } else if k.key == Key::Tab && k.mods == Mods::NONE {
                    if !self.read_only {
                        self.type_char('\t');
                        self.track_cursor(false);
                    }
                    ev.clear();
                }
            }
            Event::Command(m) if self.vs.is_focused() => {
                let c = m.command;
                if matches!(
                    c,
                    cm::UNDO | cm::REDO | cm::CUT | cm::COPY | cm::PASTE | cm::CLEAR | cm::FIND | cm::REPLACE | cm::SEARCH_AGAIN | cm::SELECT_ALL
                ) && self.command(c, false, ctx)
                {
                    ev.clear();
                }
            }
            Event::Broadcast(m) => match (&m.command, &m.info) {
                (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.v_scroll => {
                    self.scroll_to(self.delta.x, *value);
                    self.last_sync = None;
                }
                (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.h_scroll => {
                    self.scroll_to(*value, self.delta.y);
                    self.last_sync = None;
                }
                (&cm::SCROLL_BAR_CLICKED, Info::Id(sb)) if is_own_bar(*sb, self.v_scroll, self.h_scroll) && !self.vs.is_selected() => {
                    ctx.select(id);
                }
                _ => {}
            },
            _ => {}
        }
        self.sync(ctx);
    }

    /// Результаты диалогов поиска/замены и вопроса о замене.
    pub(super) fn editor_exec_result(&mut self, tag_: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if self.read_only && matches!(tag_, tag::REPLACE | tag::PROMPT) {
            return;
        }
        match tag_ {
            tag::FIND | tag::REPLACE if command == cm::OK => {
                let data = view.get_data();
                if let Some(items) = data.as_list() {
                    let mut it = items.iter();
                    self.find_str = it.next().and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if tag_ == tag::REPLACE {
                        self.replace_str = it.next().and_then(|v| v.as_str()).unwrap_or("").to_string();
                    }
                    let opts = it.next().and_then(|v| v.as_u32()).unwrap_or(0) as u16;
                    // Флажки диалога: 0 — регистр, 1 — целые слова, (замена) 2 — спрашивать, 3 — заменить все.
                    self.editor_flags = opts & (ef::CASE_SENSITIVE | ef::WHOLE_WORDS_ONLY | ef::PROMPT_ON_REPLACE | ef::REPLACE_ALL);
                    if tag_ == tag::REPLACE {
                        self.editor_flags |= ef::DO_REPLACE;
                    }
                }
                self.do_search_replace(ctx);
            }
            tag::PROMPT => match command {
                cm::YES => {
                    let r = self.replace_str.clone();
                    self.insert_text(&r, false);
                    self.track_cursor(false);
                    if self.editor_flags & ef::REPLACE_ALL != 0 {
                        self.do_search_replace(ctx);
                    }
                }
                cm::NO if self.editor_flags & ef::REPLACE_ALL != 0 => {
                    self.do_search_replace(ctx);
                }
                _ => {}
            },
            _ => {}
        }
        self.sync(ctx);
    }

    /// Обновление команд (`updateCommands`).
    pub(super) fn editor_update_commands(&self, ctx: &mut Ctx) {
        let focused = self.vs.is_focused();
        let editable = focused && !self.read_only;
        let sel = self.selection().is_some();
        ctx.set_command(cm::UNDO, editable && !self.undo.is_empty());
        ctx.set_command(cm::REDO, editable && !self.redo.is_empty());
        ctx.set_command(cm::CUT, editable && sel);
        ctx.set_command(cm::COPY, focused && sel);
        ctx.set_command(cm::CLEAR, editable && sel);
        ctx.set_command(cm::PASTE, editable && ctx.clipboard.has_text());
        ctx.set_command(cm::FIND, focused);
        ctx.set_command(cm::REPLACE, editable);
        ctx.set_command(cm::SEARCH_AGAIN, focused);
    }
}
