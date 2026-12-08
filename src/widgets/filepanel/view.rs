//! Отрисовка и обработка событий панели (`impl View for FilePanel`),
//! быстрый поиск по имени и строка сведений.

use crate::color::Attr;
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, KeyEvent};
use crate::geometry::Rect;
use crate::locale::tr;
use crate::text::{center_width, fit_path_left, fit_width, str_width};
use crate::view::{default_handle_event, sf, Ctx, DrawCtx, View};
use crate::widgets::listnav::{without_shift, HomeEnd, ListKeys, ListMove};
use crate::widgets::typeahead::find_cyclic;
use crate::widgets::Align;

use super::colors::FilePanelColors;
use super::entry::{FileKind, PanelEntry};
use super::format::{format_size_full, format_size_short, format_time_full, format_time_short};
use super::panel::FilePanel;

impl View for FilePanel {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let f = self.frame(dc);
        let (w, h) = (f.w, self.vs.size.y.max(1));
        dc.write_line(0, 0, w as i32, 1, &self.top_line(&f));
        if h > 1 {
            dc.write_line(0, 1, w as i32, 1, &self.header_line(&f));
        }
        let rows = self.rows();
        let list_end = (2 + rows as i32).min(h - 3).max(2);
        for (row, y) in (2..list_end).enumerate() {
            dc.write_line(0, y, w as i32, 1, &self.file_line(&f, row, rows));
        }
        if h >= 4 {
            dc.write_line(0, h - 3, w as i32, 1, &self.separator_line(&f));
            dc.write_line(0, h - 2, w as i32, 1, &self.info_line(&f));
        }
        if h >= 2 {
            dc.write_line(0, h - 1, w as i32, 1, &self.bottom_line(&f));
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        match ev {
            Event::KeyDown(k) if self.vs.is_focused() => {
                let k = *k;
                if self.quick.is_some() && self.quick_key(k) {
                    ev.clear();
                    self.post_dir_changed(ctx);
                    return;
                }
                let handled = match (k.key, k.mods.ctrl, k.mods.alt, k.mods.shift) {
                    (Key::Up, true, false, _) => {
                        self.move_cursor(-10);
                        true
                    }
                    (Key::Down, true, false, _) => {
                        self.move_cursor(10);
                        true
                    }
                    (Key::Left, false, false, _) | (Key::Backspace, false, false, _) | (Key::PgUp, true, false, _) => {
                        self.go_up();
                        true
                    }
                    (Key::Right, false, false, _) | (Key::PgDn, true, false, _) => {
                        self.enter();
                        true
                    }
                    (Key::Enter, false, false, false) => {
                        self.activate(ctx);
                        true
                    }
                    (Key::Ins, false, false, false) | (Key::Char(' '), false, false, _) => {
                        self.toggle_mark();
                        self.move_cursor(1);
                        true
                    }
                    (Key::Char(c), true, false, _) if c.eq_ignore_ascii_case(&'r') => {
                        self.refresh();
                        true
                    }
                    (Key::Char(c), true, false, _) if c.eq_ignore_ascii_case(&'s') => {
                        self.quick = Some(String::new());
                        true
                    }
                    (Key::Char(c), false, true, _) if c.is_alphanumeric() => {
                        let s: String = c.to_lowercase().collect();
                        let t = self.tab();
                        let found = find_cyclic(t.view.len(), t.cursor + 1, |i| t.entries[t.view[i]].name.to_lowercase().starts_with(&s));
                        match found {
                            Some(i) => {
                                self.set_cursor(i);
                                true
                            }
                            None => false,
                        }
                    }
                    // ↑ ↓ PgUp PgDn Home End (Shift не важен, с Alt — нет).
                    (_, _, false, _) => self.nav_key(k),
                    _ => false,
                };
                if handled {
                    ev.clear();
                }
            }
            Event::MouseDown(m) => {
                self.quick = None;
                let p = self.vs.make_local(m.pos);
                if p.y == 0 {
                    if let Some(i) = self.tab_spans().iter().position(|(a, b, _)| p.x >= *a && p.x < *b) {
                        self.select_tab(i);
                    }
                } else if p.y >= 2 && p.y < 2 + self.rows() as i32 && p.x > 0 && p.x < self.vs.size.x - 1 {
                    let idx = self.tab().top + (p.y - 2) as usize;
                    if idx < self.tab().view.len() {
                        self.set_cursor(idx);
                        if m.buttons & crate::event::MB_RIGHT != 0 {
                            self.toggle_mark();
                        } else if m.double {
                            self.activate(ctx);
                        }
                    }
                }
                ev.clear();
            }
            Event::MouseWheel(m) => {
                self.move_cursor(m.wheel as i64 * 3);
                ev.clear();
            }
            Event::Broadcast(msg) if msg.command == cm::RELEASED_FOCUS && msg.info == Info::Id(self.vs.id) => {
                self.quick = None;
            }
            _ => {}
        }
        self.post_dir_changed(ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        let keep = self.active;
        for i in 0..self.tabs.len() {
            self.active = i;
            self.clamp_cursor();
        }
        self.active = keep;
    }
}

/// Клавиши движения: Home/End — к первой и последней записи
/// (Ctrl+PgUp/PgDn у панели — переход в каталог выше и внутрь).
const PANEL_KEYS: ListKeys = ListKeys { home_end: HomeEnd::List, ctrl_home_end: true, ctrl_page: false };

/// Общее для всех строк панели при отрисовке.
struct Frame {
    c: FilePanelColors,
    w: usize,
    focused: bool,
    /// Цвет рамки.
    fattr: Attr,
    /// Линии рамки: у активной панели — двойные.
    hl: char,
    vl: char,
    tl: char,
    tr_: char,
    bl: char,
    br: char,
    ml: char,
    mr: char,
    /// Ширина столбцов имени, размера и даты (0 — столбца нет).
    nw: usize,
    sw: usize,
    dw: usize,
    /// Где стоят разделители столбцов.
    seps: Vec<usize>,
}

impl FilePanel {
    /// Общее для всех строк: цвета, ширина, линии рамки, столбцы.
    fn frame(&self, dc: &DrawCtx) -> Frame {
        let c = self.colors(dc);
        let w = self.vs.size.x.max(2) as usize;
        let focused = self.vs.is_focused() || (self.vs.state & sf::SELECTED != 0 && self.vs.state & sf::ACTIVE != 0);
        let fattr = if focused { c.frame_active } else { c.frame };
        let (hl, vl, tl, tr_, bl, br, ml, mr) =
            if focused { ('═', '║', '╔', '╗', '╚', '╝', '╟', '╢') } else { ('─', '│', '┌', '┐', '└', '┘', '├', '┤') };
        let (nw, sw, dw) = self.columns();
        let seps: Vec<usize> = {
            let mut v = Vec::new();
            if sw > 0 {
                v.push(1 + nw);
            }
            if dw > 0 {
                v.push(1 + nw + 1 + sw);
            }
            v
        };
        Frame { c, w, focused, fattr, hl, vl, tl, tr_, bl, br, ml, mr, nw, sw, dw, seps }
    }

    /// Верхняя рамка: вкладки или путь, флаги справа.
    fn top_line(&self, f: &Frame) -> DrawBuffer {
        let (c, w, focused, fattr, hl, tl, tr_) = (&f.c, f.w, f.focused, f.fattr, f.hl, f.tl, f.tr_);
        let t = self.tab();
        let mut b = DrawBuffer::new(w);
        b.move_char(0, hl, fattr, w);
        b.move_char(0, tl, fattr, 1);
        b.move_char(w - 1, tr_, fattr, 1);
        let flags = self.flags();
        let fl = str_width(&flags);
        if w > fl + 4 {
            b.move_str(w - 1 - fl - 1, &flags, fattr);
        }
        let spans = self.tab_spans();
        if spans.is_empty() {
            let title = match &t.listing {
                Some(l) => format!("{} [{}]", t.path.display(), l.title),
                None => t.path.display().to_string(),
            };
            let room = w.saturating_sub(fl + 6);
            let title = format!(" {} ", fit_path_left(&title, room));
            b.move_str(2, &title, if focused { c.title_active } else { c.title });
        } else {
            for (i, (x0, _, label)) in spans.iter().enumerate() {
                let a = if i == self.active {
                    if focused {
                        c.title_active
                    } else {
                        c.header
                    }
                } else {
                    c.title
                };
                b.move_str(*x0 as usize, label, a);
            }
        }
        b
    }

    /// Заголовки столбцов.
    fn header_line(&self, f: &Frame) -> DrawBuffer {
        let (c, w, fattr, vl, nw, sw, dw, seps) = (&f.c, f.w, f.fattr, f.vl, f.nw, f.sw, f.dw, &f.seps);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', c.info, w);
        b.move_char(0, vl, fattr, 1);
        b.move_char(w - 1, vl, fattr, 1);
        b.move_str(1, &center_width(tr("Name"), nw), c.header);
        if sw > 0 {
            b.move_str(2 + nw, &center_width(tr("Size"), sw), c.header);
        }
        if dw > 0 {
            b.move_str(3 + nw + sw, &center_width(tr("Modified"), dw), c.header);
        }
        for &x in seps {
            b.move_char(x, '│', fattr, 1);
        }
        b
    }

    /// Строка списка файлов `row` (от верха видимой части) из `rows`.
    fn file_line(&self, f: &Frame, row: usize, rows: usize) -> DrawBuffer {
        let (c, w, focused, fattr, vl, nw, sw, dw, seps) = (&f.c, f.w, f.focused, f.fattr, f.vl, f.nw, f.sw, f.dw, &f.seps);
        let t = self.tab();
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', c.info, w);
        let idx = t.top + row;
        if let Some(&ei) = t.view.get(idx) {
            let e = &t.entries[ei];
            let marked = t.marked.contains(&e.path);
            let is_cur = idx == t.cursor && focused;
            let attr = match (is_cur, marked) {
                (true, true) => c.marked_cursor,
                (true, false) => c.cursor,
                (false, true) => c.marked,
                (false, false) => c.classes[e.class() as usize],
            };
            let mark = match e.kind {
                FileKind::Parent => ' ',
                FileKind::Dir => '/',
                FileKind::Link { .. } => '@',
                FileKind::Other => '|',
                FileKind::File if e.executable => '*',
                FileKind::File => ' ',
            };
            let mark = if marked { '√' } else { mark };
            let name = format!("{}{}", mark, e.name);
            b.move_str(1, &fit_width(&name, nw, Align::Left), attr);
            if sw > 0 {
                let size = match e.kind {
                    FileKind::Parent => tr("<UP>").to_string(),
                    _ if e.is_dir() => match t.dir_sizes.get(&e.path) {
                        Some(&s) => format_size_short(s),
                        None if matches!(e.kind, FileKind::Link { .. }) => tr("<LINK>").to_string(),
                        None => tr("<DIR>").to_string(),
                    },
                    _ => format_size_short(e.size),
                };
                b.move_char(1 + nw, ' ', attr, 1);
                b.move_str(2 + nw, &fit_width(&size, sw, Align::Right), attr);
            }
            if dw > 0 {
                b.move_char(2 + nw + sw, ' ', attr, 1);
                b.move_str(3 + nw + sw, &fit_width(&format_time_short(e.modified), dw, Align::Right), attr);
            }
            if is_cur {
                // Курсор — во всю ширину, разделители его цветом.
                for &x in seps {
                    b.move_char(x, '│', attr, 1);
                }
            }
        }
        b.move_char(0, vl, fattr, 1);
        b.move_char(w - 1, vl, fattr, 1);
        let cur_row = t.view.get(t.top + row).is_some() && t.top + row == t.cursor && focused;
        if !cur_row {
            for &x in seps {
                b.move_char(x, '│', fattr, 1);
            }
        }
        // Ползунок прокрутки на правой рамке.
        if t.view.len() > rows && rows > 1 {
            let thumb = t.cursor * (rows - 1) / (t.view.len() - 1).max(1);
            if row == thumb {
                b.move_char(w - 1, '■', fattr, 1);
            }
        }
        b
    }

    /// Разделитель над строкой сведений.
    fn separator_line(&self, f: &Frame) -> DrawBuffer {
        let (w, fattr, ml, mr, seps) = (f.w, f.fattr, f.ml, f.mr, &f.seps);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, '─', fattr, w);
        b.move_char(0, ml, fattr, 1);
        b.move_char(w - 1, mr, fattr, 1);
        for &x in seps {
            b.move_char(x, '┴', fattr, 1);
        }
        b
    }

    /// Строка сведений: о текущем файле или строка поиска.
    fn info_line(&self, f: &Frame) -> DrawBuffer {
        let (c, w, fattr, vl) = (&f.c, f.w, f.fattr, f.vl);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', c.info, w);
        b.move_char(0, vl, fattr, 1);
        b.move_char(w - 1, vl, fattr, 1);
        b.move_str(1, &fit_width(&self.info_text(), w - 2, Align::Left), c.info);
        if let Some(q) = &self.quick {
            let s = format!("{} {}", tr("Search:"), q);
            b.move_str(1, &fit_width(&s, w - 2, Align::Left), c.marked);
        }
        b
    }

    /// Нижняя рамка: итог по каталогу.
    fn bottom_line(&self, f: &Frame) -> DrawBuffer {
        let (w, fattr, hl, bl, br) = (f.w, f.fattr, f.hl, f.bl, f.br);
        let t = self.tab();
        let mut b = DrawBuffer::new(w);
        b.move_char(0, hl, fattr, w);
        b.move_char(0, bl, fattr, 1);
        b.move_char(w - 1, br, fattr, 1);
        let files: Vec<&PanelEntry> = t.view.iter().map(|&i| &t.entries[i]).filter(|e| !e.is_dir()).collect();
        let bytes: u64 = files.iter().map(|e| e.size).sum();
        let s = format!(" {} {}, {} ", tr("Files:"), files.len(), format_size_full(bytes));
        if str_width(&s) + 4 <= w {
            b.move_str((w - str_width(&s)) / 2, &s, fattr);
        }
        b
    }
}

impl FilePanel {
    /// ↑ ↓ PgUp PgDn Home End (Shift не важен). `false` — клавиша не про
    /// движение по списку.
    fn nav_key(&mut self, k: KeyEvent) -> bool {
        let Some(mv) = PANEL_KEYS.action(k.key, without_shift(k.mods)) else {
            return false;
        };
        let rows = self.rows();
        let t = self.tab();
        let (cur, len, top) = (t.cursor, t.view.len(), t.top);
        // В пустом списке ↑ ↓ PgUp PgDn ничего не делают, а Home/End, как и
        // раньше, приводят курсор в порядок.
        if len > 0 || matches!(mv, ListMove::First | ListMove::Last) {
            // PgUp/PgDn листают на страницу без одной строки.
            self.set_cursor(mv.target(cur, len, top, rows, rows.saturating_sub(1).max(1)));
        }
        true
    }

    /// Клавиши в режиме быстрого поиска. `true` — клавиша поглощена.
    fn quick_key(&mut self, k: KeyEvent) -> bool {
        let q = self.quick.clone().unwrap_or_default();
        match k.key {
            Key::Esc => {
                self.quick = None;
                true
            }
            Key::Backspace => {
                let mut q = q;
                q.pop();
                if !q.is_empty() {
                    self.quick_find(&q);
                }
                self.quick = Some(q);
                true
            }
            Key::Char(c) if !k.mods.ctrl && !k.mods.alt => {
                let s = format!("{}{}", q, c);
                if self.quick_find(&s) {
                    self.quick = Some(s);
                }
                true
            }
            Key::Char(c) if k.mods.ctrl && c.eq_ignore_ascii_case(&'s') => {
                // Повторный Ctrl+S — следующее совпадение.
                if !q.is_empty() {
                    let ql = q.to_lowercase();
                    let t = self.tab();
                    if let Some(i) = find_cyclic(t.view.len(), t.cursor + 1, |i| t.entries[t.view[i]].name.to_lowercase().contains(&ql)) {
                        self.set_cursor(i);
                    }
                }
                true
            }
            _ => {
                // Любая другая клавиша заканчивает поиск и работает как обычно.
                self.quick = None;
                false
            }
        }
    }

    /// Текст строки сведений.
    fn info_text(&self) -> String {
        let t = self.tab();
        if let Some(e) = &t.error {
            return e.clone();
        }
        let marked = self.marked();
        if !marked.is_empty() {
            let bytes: u64 = marked.iter().map(|e| self.dir_size(&e.path).unwrap_or(e.size)).sum();
            return format!("{} {}, {}", tr("Selected:"), marked.len(), format_size_full(bytes));
        }
        match self.current() {
            Some(e) if e.is_parent() => tr("Up").to_string(),
            Some(e) => {
                let size = if e.is_dir() { self.dir_size(&e.path).map(format_size_full).unwrap_or_default() } else { format_size_full(e.size) };
                format!("{}  {}  {}  {}", e.name, size, e.perms_string(), format_time_full(e.modified))
            }
            None => String::new(),
        }
    }
}
