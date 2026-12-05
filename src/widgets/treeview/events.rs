//! События: мышь, колесо, клавиши, сообщения полос прокрутки.

use crate::event::{cm, Info, Key, KeyEvent, Mods, MouseEvent};
use crate::view::Ctx;
use crate::widgets::scrolling::is_own_bar;

use super::rows::Hit;
use super::tree::TreeView;

impl TreeView {
    /// Нажатие кнопки мыши: курсор на строку, щелчок по значку раскрытия
    /// или флажку, двойной щелчок по тексту — «выбрать».
    pub(super) fn on_mouse_down(&mut self, m: MouseEvent, ctx: &mut Ctx) {
        let p = self.vs.make_local(m.pos);
        if p.y >= 0 {
            let row = self.top + p.y as usize;
            if row < self.rows.len() {
                self.cursor = row;
                self.ensure_visible();
                let x = (p.x.max(0) as usize) + self.left;
                let path = self.rows[row].path.clone();
                match self.hit(row, x) {
                    Hit::Marker => self.toggle(&path),
                    Hit::Check => self.toggle_check(&path),
                    Hit::Text if m.double => {
                        self.activate(ctx);
                    }
                    Hit::Text => {}
                }
            }
        }
    }

    /// Колесо мыши: прокрутка строк (с Shift — по горизонтали).
    pub(super) fn on_wheel(&mut self, m: &MouseEvent) {
        if m.mods.shift {
            self.scroll_h(m.wheel as i64 * 4);
        } else {
            // Колесо прокручивает список, курсор остаётся в видимой части.
            let max_top = self.rows.len().saturating_sub(self.page()) as i64;
            self.top = (self.top as i64 + m.wheel as i64 * 3).clamp(0, max_top) as usize;
            let page = self.page();
            if self.cursor < self.top {
                self.cursor = self.top;
            } else if self.cursor >= self.top + page {
                self.cursor = self.top + page - 1;
            }
        }
    }

    /// Клавиша. `true` — клавиша поглощена.
    pub(super) fn on_key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> bool {
        let cur = self.cursor as i64;
        let page = self.page() as i64;
        let path = self.cursor_path();
        let node = path.as_ref().and_then(|p| self.node(p));
        let has = node.map(|n| n.has_children()).unwrap_or(false);
        let open = node.map(|n| n.expanded && !n.children.is_empty()).unwrap_or(false);
        let text = node.map(|n| n.text.clone());
        // Любая клавиша, кроме букв, начинает быстрый поиск заново.
        if k.text_char().is_none() && k.key != Key::Backspace {
            self.search.clear();
        }
        match (k.key, k.mods) {
            (Key::Up, Mods::NONE) => {
                self.move_cursor(cur - 1);
                true
            }
            (Key::Down, Mods::NONE) => {
                self.move_cursor(cur + 1);
                true
            }
            (Key::PgUp, Mods::NONE) => {
                self.move_cursor(cur - (page - 1).max(1));
                true
            }
            (Key::PgDn, Mods::NONE) => {
                self.move_cursor(cur + (page - 1).max(1));
                true
            }
            (Key::Home, _) | (Key::PgUp, Mods::CTRL) => {
                self.move_cursor(0);
                true
            }
            (Key::End, _) | (Key::PgDn, Mods::CTRL) => {
                self.move_cursor(self.rows.len() as i64 - 1);
                true
            }
            (Key::Right, Mods::NONE) => {
                if let Some(p) = &path {
                    if open {
                        self.move_cursor(cur + 1);
                    } else if has {
                        self.expand(p);
                    }
                }
                true
            }
            (Key::Left, Mods::NONE) => {
                if let Some(p) = &path {
                    if open {
                        self.collapse(p);
                    } else if p.len() > 1 {
                        self.select_path(&p[..p.len() - 1]);
                    }
                }
                true
            }
            (Key::Left, Mods::CTRL) => {
                self.scroll_h(-4);
                true
            }
            (Key::Right, Mods::CTRL) => {
                self.scroll_h(4);
                true
            }
            (Key::Char('+'), _) => {
                if let Some(p) = &path {
                    self.expand(p);
                }
                true
            }
            (Key::Char('-'), _) => {
                if let Some(p) = &path {
                    self.collapse(p);
                }
                true
            }
            (Key::Char('*'), _) => {
                if let Some(p) = &path {
                    self.expand_subtree(p, 8);
                }
                true
            }
            (Key::Char(' '), Mods::NONE) => {
                if let Some(p) = &path {
                    if self.checkboxes {
                        self.toggle_check(p);
                    } else if has {
                        self.toggle(p);
                    }
                }
                true
            }
            (Key::Enter, Mods::NONE) => self.activate(ctx),
            (Key::Backspace, Mods::NONE) => {
                if self.search.pop().is_none() {
                    // Без поиска Backspace — к родителю.
                    if let Some(p) = &path {
                        if p.len() > 1 {
                            self.select_path(&p[..p.len() - 1]);
                        }
                    }
                }
                true
            }
            (Key::Ins, Mods::CTRL) => {
                if let Some(t) = &text {
                    ctx.clipboard.set(t);
                }
                true
            }
            (Key::Char(c), Mods::CTRL) if c.eq_ignore_ascii_case(&'c') => {
                if let Some(t) = &text {
                    ctx.clipboard.set(t);
                }
                true
            }
            _ => match k.text_char() {
                Some(c) if !c.is_control() => {
                    self.quick_search(c);
                    true
                }
                _ => false,
            },
        }
    }

    /// Сообщения полос прокрутки: перемещение бегунка и щелчок по полосе.
    pub(super) fn on_broadcast(&mut self, command: u16, info: &Info, ctx: &mut Ctx) {
        let id = self.vs.id;
        match (&command, info) {
            (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.v_scroll => {
                self.move_cursor((*value).max(0) as i64);
                self.last_sent = None;
            }
            (&cm::SCROLL_BAR_CHANGED, Info::Scroll { id: sb, value, .. }) if Some(*sb) == self.h_scroll => {
                self.left = ((*value).max(0) as usize).min(self.max_left());
                self.last_sent = None;
            }
            (&cm::SCROLL_BAR_CLICKED, Info::Id(sb)) if is_own_bar(*sb, self.v_scroll, self.h_scroll) && !self.vs.is_selected() => {
                ctx.select(id);
            }
            _ => {}
        }
    }
}
