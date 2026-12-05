//! Внутреннее устройство: видимые строки, прокрутка, отрисовка строки,
//! попадание мыши, быстрый поиск, связь с полосами прокрутки.

use std::time::Instant;

use crate::color::Attr;
use crate::event::{cm, Info};
use crate::text::{char_width, str_width};
use crate::view::{Ctx, DrawCtx};

use super::node::{CheckState, TreeNode, TreePath};
use super::style::{TreeColors, DEFAULT_TREE_COLORS};
use super::tree::{Row, TreeView, SEARCH_TIMEOUT};

impl TreeView {
    // ------------------------------------------------------------------
    // Внутреннее: строки и прокрутка
    // ------------------------------------------------------------------

    pub(super) fn rebuild(&mut self) {
        let cur = self.cursor_path();
        self.rebuild_keep(cur);
    }

    pub(super) fn rebuild_keep(&mut self, cur: Option<TreePath>) {
        fn collect(nodes: &[TreeNode], prefix: &mut TreePath, guides: &mut Vec<bool>, out: &mut Vec<Row>) {
            for (i, n) in nodes.iter().enumerate() {
                let last = i + 1 == nodes.len();
                prefix.push(i);
                out.push(Row { path: prefix.clone(), guides: guides.clone(), last });
                if n.expanded && !n.children.is_empty() {
                    guides.push(!last);
                    collect(&n.children, prefix, guides, out);
                    guides.pop();
                }
                prefix.pop();
            }
        }
        let mut rows = Vec::new();
        collect(&self.roots, &mut Vec::new(), &mut Vec::new(), &mut rows);
        self.rows = rows;
        self.max_width = (0..self.rows.len()).map(|i| self.row_width(i)).max().unwrap_or(0);
        // Курсор: тот же путь или ближайший видимый предок.
        if let Some(mut p) = cur {
            while !p.is_empty() {
                if let Some(i) = self.rows.iter().position(|r| r.path == p) {
                    self.cursor = i;
                    break;
                }
                p.pop();
            }
        }
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        self.left = self.left.min(self.max_left());
        self.ensure_visible();
    }

    /// Ширина отступа и стрелки строки: 2 ячейки на уровень + ответвление,
    /// стрелка и пробел.
    pub(super) fn prefix_width(r: &Row) -> usize {
        r.level() * 2 + 3
    }

    /// Ширина строки целиком.
    fn row_width(&self, i: usize) -> usize {
        let r = &self.rows[i];
        let n = match self.node(&r.path) {
            Some(n) => n,
            None => return 0,
        };
        let mut w = Self::prefix_width(r) + str_width(&n.text);
        if self.checkboxes {
            w += 4;
        }
        if let Some(c) = n.icon {
            w += char_width(c) + 1;
        }
        w
    }

    pub(super) fn page(&self) -> usize {
        self.vs.size.y.max(1) as usize
    }

    pub(super) fn max_left(&self) -> usize {
        self.max_width.saturating_sub(self.vs.size.x.max(0) as usize)
    }

    pub(super) fn ensure_visible(&mut self) {
        let page = self.page();
        if self.cursor < self.top {
            self.top = self.cursor;
        } else if self.cursor >= self.top + page {
            self.top = self.cursor + 1 - page;
        }
        let max_top = self.rows.len().saturating_sub(page);
        self.top = self.top.min(max_top);
    }

    pub(super) fn move_cursor(&mut self, to: i64) {
        let n = self.rows.len() as i64;
        if n == 0 {
            return;
        }
        self.cursor = to.clamp(0, n - 1) as usize;
        self.ensure_visible();
    }

    pub(super) fn scroll_h(&mut self, d: i64) {
        self.left = (self.left as i64 + d).clamp(0, self.max_left() as i64) as usize;
    }

    /// Цвета: свои или по палитре владельца (как у таблицы).
    pub(super) fn palette_colors(&self, dc: &DrawCtx) -> TreeColors {
        if let Some(c) = self.colors {
            return c;
        }
        let pick = |n: [u8; 4]| TreeColors { normal: dc.color(n[0]), cursor: dc.color(n[1]), cursor_inactive: dc.color(n[2]), lines: dc.color(n[3]) };
        // [обычный, курсор, курсор без фокуса, линии]
        match dc.owner_palette_len() {
            // Окно: 6 — текст, 7 — выделенный текст, 4 — полоса прокрутки, 1 — пассивная рамка.
            8 => pick([6, 7, 4, 1]),
            // Диалог: 26–29 — цвета списка.
            32 => pick([26, 27, 28, 29]),
            // Прямо на рабочем столе — номера синего окна в палитре приложения.
            n if n >= 100 => pick([13, 14, 11, 8]),
            _ => DEFAULT_TREE_COLORS,
        }
    }

    /// Куски строки `i`: (текст, атрибут). Отступ и стрелка — цветом линий,
    /// остальное — `text_attr`.
    pub(super) fn segments(&self, i: usize, text_attr: Attr, lines_attr: Attr) -> Vec<(String, Attr)> {
        let r = &self.rows[i];
        let n = match self.node(&r.path) {
            Some(n) => n,
            None => return Vec::new(),
        };
        let g = &self.glyphs;
        let mut prefix = String::new();
        for &v in &r.guides {
            prefix.push(if self.show_lines && v { g.vert } else { ' ' });
            prefix.push(' ');
        }
        prefix.push(if self.show_lines {
            if r.last {
                g.corner
            } else {
                g.tee
            }
        } else {
            ' '
        });
        prefix.push(if n.has_children() {
            if n.expanded && !n.children.is_empty() {
                g.expanded
            } else {
                g.collapsed
            }
        } else if self.show_lines {
            g.horiz
        } else {
            ' '
        });
        prefix.push(' ');
        let mut out = vec![(prefix, lines_attr)];
        let mut rest = String::new();
        if self.checkboxes {
            let c = match n.check_state() {
                CheckState::Checked => g.check_on,
                CheckState::Partial => g.check_partial,
                CheckState::Unchecked => g.check_off,
            };
            rest.push('[');
            rest.push(c);
            rest.push_str("] ");
        }
        if let Some(ic) = n.icon {
            rest.push(ic);
            rest.push(' ');
        }
        rest.push_str(&n.text);
        out.push((rest, text_attr));
        out
    }

    /// Что под точкой строки: стрелка, флажок или текст.
    pub(super) fn hit(&self, row: usize, x: usize) -> Hit {
        let r = &self.rows[row];
        let marker = r.level() * 2 + 1;
        let has = self.node(&r.path).map(|n| n.has_children()).unwrap_or(false);
        if has && (x == marker || x == marker - 1) {
            return Hit::Marker;
        }
        let pw = Self::prefix_width(r);
        if self.checkboxes && x >= pw && x < pw + 3 {
            return Hit::Check;
        }
        Hit::Text
    }

    /// Действие Enter / двойного щелчка.
    pub(super) fn activate(&mut self, ctx: &mut Ctx) -> bool {
        let path = match self.cursor_path() {
            Some(p) => p,
            None => return false,
        };
        let has = self.node(&path).map(|n| n.has_children()).unwrap_or(false);
        if self.enter_toggles && has {
            self.toggle(&path);
            true
        } else {
            ctx.message(cm::LIST_ITEM_SELECTED, Info::Id(self.vs.id));
            false
        }
    }

    /// Быстрый поиск: перейти к строке, текст которой начинается с набранного.
    pub(super) fn quick_search(&mut self, c: char) -> bool {
        let now = Instant::now();
        if self.search_at.map(|t| now.duration_since(t) > SEARCH_TIMEOUT).unwrap_or(true) {
            self.search.clear();
        }
        self.search_at = Some(now);
        self.search.push(c);
        let want = self.search.to_lowercase();
        let n = self.rows.len();
        // С первой буквы ищем со следующей строки (повтор буквы — следующее
        // совпадение), дальше — с текущей.
        let start = if self.search.chars().count() == 1 { self.cursor + 1 } else { self.cursor };
        for k in 0..n {
            let i = (start + k) % n;
            if let Some(node) = self.node(&self.rows[i].path) {
                if node.text.to_lowercase().starts_with(&want) {
                    self.cursor = i;
                    self.ensure_visible();
                    return true;
                }
            }
        }
        // Нет совпадения — буква не добавляется.
        self.search.pop();
        false
    }

    /// Сообщить полосам прокрутки и владельцу об изменениях.
    pub(super) fn sync(&mut self, ctx: &mut Ctx) {
        let key = (self.cursor, self.rows.len(), self.left, self.max_width, self.vs.size.x, self.vs.size.y);
        if self.last_sent != Some(key) {
            self.last_sent = Some(key);
            if let Some(id) = self.v_scroll {
                let page = (self.page() as i32 - 1).max(1);
                let max = self.rows.len().saturating_sub(1) as i32;
                ctx.message(cm::SCROLL_BAR_SET, Info::Scroll { id, value: self.cursor as i32, min: 0, max, page, arrow: 1 });
            }
            if let Some(id) = self.h_scroll {
                let page = (self.vs.size.x - 1).max(1);
                ctx.message(cm::SCROLL_BAR_SET, Info::Scroll { id, value: self.left as i32, min: 0, max: self.max_left() as i32, page, arrow: 1 });
            }
        }
        let id = self.vs.id;
        let mut pending = std::mem::take(&mut self.pending);
        pending.dedup();
        for c in pending {
            ctx.message(c, Info::Id(id));
        }
        let cur = self.cursor_path();
        if cur != self.last_cursor {
            self.last_cursor = cur;
            ctx.message(cm::TREE_CURSOR_MOVED, Info::Id(id));
        }
    }
}

/// Часть строки под мышью.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Marker,
    Check,
    Text,
}
