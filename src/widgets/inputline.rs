//! Строка ввода (`TInputLine`).
//!
//! Поддерживает: перемещение курсора, выделение (Shift+стрелки, мышь),
//! режимы вставки/замены (Ins), удаление, буфер обмена
//! (Ctrl+Ins/Shift+Ins/Shift+Del, а также Ctrl+C/Ctrl+V/Ctrl+X),
//! прокрутку длинного текста, ограничение длины, проверку (`validator`).

use crate::color::palettes;
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, KeyEvent, Mods};
use crate::geometry::Rect;
use crate::text::{attaches_to_previous, ceil_boundary, char_width, floor_boundary, graphemes, next_boundary, prev_boundary};
use crate::view::{default_handle_event, of, sf, Ctx, DrawCtx, Value, View, ViewState};

use crate::widgets::validate::Validator;

/// Стрелки прокрутки (`TInputLine::leftArrow` / `rightArrow`).
const LEFT_ARROW: char = '◄';
const RIGHT_ARROW: char = '►';

pub struct InputLine {
    pub vs: ViewState,
    /// Текст (как массив символов, чтобы позиции были «по символам»).
    data: Vec<char>,
    /// Максимальная длина в символах.
    pub max_len: usize,
    /// Позиция курсора (номер символа).
    cur_pos: usize,
    /// Первый видимый символ.
    first_pos: usize,
    sel_start: usize,
    sel_end: usize,
    /// Опорная точка выделения (откуда начали выделять).
    anchor: Option<usize>,
    /// Проверка ввода (`TValidator`): некорректный набор откатывается,
    /// а некорректное значение не даёт закрыть диалог.
    pub validator: Option<Box<dyn Validator>>,
    /// Номер списка истории ввода (связанный значок [`crate::History`]).
    pub history_id: Option<u16>,
    /// Режим пароля: вместо символов рисуется этот знак (обычно `•`),
    /// текст нельзя скопировать или вырезать в буфер обмена, он не
    /// попадает в историю. См. [`InputLine::password`].
    pub mask: Option<char>,
    /// Показать пароль как есть (кнопка «глаз»), не выходя из режима пароля.
    pub reveal: bool,
    /// Источник подсказок автодополнения: по введённому тексту возвращает
    /// варианты. См. [`InputLine::with_suggestions`].
    completer: Option<Completer>,
    /// Какой из подходящих вариантов показан (листается ↑ ↓).
    suggest_idx: usize,
}

/// Функция подсказок автодополнения: текст → варианты.
pub type Completer = Box<dyn Fn(&str) -> Vec<String>>;

/// Данные, которые валидатор восстанавливает при отклонении правки.
struct EditSnapshot {
    data: Vec<char>,
    cursor: usize,
    first: usize,
    selection: (usize, usize),
}

/// `text` начинается с `prefix` без учёта регистра (по символам).
fn starts_with_ci(text: &str, prefix: &str) -> bool {
    let mut t = text.chars().flat_map(char::to_lowercase);
    prefix.chars().flat_map(char::to_lowercase).all(|p| t.next() == Some(p))
}

impl InputLine {
    /// Создаёт строку ввода (аналог `TInputLine(bounds, maxLen)`).
    pub fn new(bounds: Rect, max_len: usize) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.state |= sf::CURSOR_VIS;
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        InputLine {
            vs,
            data: Vec::new(),
            max_len,
            cur_pos: 0,
            first_pos: 0,
            sel_start: 0,
            sel_end: 0,
            anchor: None,
            validator: None,
            history_id: None,
            mask: None,
            reveal: false,
            completer: None,
            suggest_idx: 0,
        }
    }

    /// Режим пароля: символы скрыты знаком `•`, копирование и история
    /// отключены. Текст по-прежнему читается через `text()`/`get_data()`.
    pub fn password(mut self) -> Self {
        self.mask = Some('\u{2022}');
        self
    }

    /// Режим пароля со своим знаком (например, `'*'` для старых терминалов).
    pub fn password_mask(mut self, mask: char) -> Self {
        self.mask = Some(mask);
        self
    }

    /// Строка в режиме пароля?
    pub fn is_password(&self) -> bool {
        self.mask.is_some()
    }

    /// Скрыт ли сейчас текст (режим пароля без `reveal`).
    fn hidden(&self) -> bool {
        self.mask.is_some() && !self.reveal
    }

    fn visible_text(&self) -> String {
        let text: String = self.data[self.first_pos.min(self.data.len())..].iter().collect();
        if self.hidden() {
            graphemes(&text).map(|_| self.mask.unwrap()).collect()
        } else {
            text
        }
    }

    /// Автодополнение по списку: пока курсор в конце текста, после него
    /// бледно показывается продолжение первого варианта, который
    /// начинается с набранного (без учёта регистра). → или End —
    /// принять, ↑ ↓ — другой вариант.
    pub fn with_suggestions<S: AsRef<str>>(self, items: &[S]) -> Self {
        let items: Vec<String> = items.iter().map(|s| s.as_ref().to_string()).collect();
        self.with_completer(move |text| items.iter().filter(|s| starts_with_ci(s, text)).cloned().collect())
    }

    /// Автодополнение своей функцией: она получает набранный текст и
    /// возвращает варианты (например, из базы или по файловой системе).
    /// Показываются только варианты, начинающиеся с набранного.
    pub fn with_completer(mut self, f: impl Fn(&str) -> Vec<String> + 'static) -> Self {
        self.completer = Some(Box::new(f));
        self
    }

    /// Подходящие варианты автодополнения для текущего текста.
    pub fn suggestions(&self) -> Vec<String> {
        let text = self.text();
        match &self.completer {
            Some(f) if !text.is_empty() => f(&text).into_iter().filter(|s| s.chars().count() > self.data.len() && starts_with_ci(s, &text)).collect(),
            _ => Vec::new(),
        }
    }

    /// Показанный вариант автодополнения целиком (если он есть сейчас:
    /// курсор в конце, ничего не выделено).
    pub fn suggestion(&self) -> Option<String> {
        if self.completer.is_none() || self.cur_pos != self.data.len() || self.has_selection() {
            return None;
        }
        let all = self.suggestions();
        if all.is_empty() {
            return None;
        }
        Some(all[self.suggest_idx % all.len()].clone())
    }

    /// Принять показанный вариант: текст заменяется им целиком.
    pub fn accept_suggestion(&mut self) -> bool {
        match self.suggestion() {
            Some(s) => {
                self.data = self.limited_data(&s);
                self.set_cursor_pos(self.data.len());
                self.suggest_idx = 0;
                true
            }
            None => false,
        }
    }

    /// Задать валидатор (аналог `setValidator`).
    pub fn with_validator(mut self, v: impl Validator + 'static) -> Self {
        self.validator = Some(Box::new(v));
        self
    }

    fn snapshot(&self) -> EditSnapshot {
        EditSnapshot { data: self.data.clone(), cursor: self.cur_pos, first: self.first_pos, selection: (self.sel_start, self.sel_end) }
    }

    fn restore(&mut self, saved: &EditSnapshot) {
        self.data.clone_from(&saved.data);
        self.cur_pos = saved.cursor;
        self.first_pos = saved.first;
        (self.sel_start, self.sel_end) = saved.selection;
    }

    /// Проверка после правки (`checkValid`): некорректная правка откатывается,
    /// автозаполнение маски дописывает литералы.
    fn check_valid(&mut self, no_auto_fill: bool, old: &EditSnapshot) {
        let v = match &self.validator {
            Some(v) => v,
            None => return,
        };
        let old_len = old.data.len();
        let mut s: String = self.data.iter().collect();
        if !v.is_valid_input(&mut s, no_auto_fill) {
            // Откат к состоянию до правки (`restoreState`).
            self.restore(old);
        } else {
            let new = self.limited_data(&s);
            if new != self.data {
                self.data = new;
                if self.cur_pos >= old_len && self.data.len() > old_len {
                    self.cur_pos = self.data.len();
                }
            }
        }
        self.cur_pos = ceil_boundary(&self.data, self.cur_pos);
        self.adjust_first();
    }

    /// Запомнить текст в истории ввода.
    fn record_history(&self) {
        if self.mask.is_some() {
            return; // пароли в историю не попадают
        }
        if let Some(h) = self.history_id {
            crate::widgets::history::history_add(h, &self.text());
        }
    }

    /// Скопировать выделенное в буфер обмена (в режиме пароля — нельзя).
    fn copy_selection(&self, ctx: &mut Ctx) {
        if self.mask.is_none() {
            ctx.clipboard.set(&self.selected_text());
        }
    }

    /// Текущий текст.
    pub fn text(&self) -> String {
        self.data.iter().collect()
    }

    /// Установить текст (курсор в конец, всё выделено — как `setData`).
    pub fn set_text(&mut self, s: &str) {
        self.data = self.limited_data(s);
        self.select_all(true);
    }

    fn limited_data(&self, s: &str) -> Vec<char> {
        let mut data: Vec<char> = s.chars().collect();
        let end = floor_boundary(&data, self.max_len);
        data.truncate(end);
        data
    }

    /// Позиция курсора (номер символа, `curPos`).
    pub fn cursor_pos(&self) -> usize {
        self.cur_pos
    }

    /// Поставить курсор (выделение снимается).
    pub fn set_cursor_pos(&mut self, pos: usize) {
        self.cur_pos = floor_boundary(&self.data, pos);
        self.sel_start = 0;
        self.sel_end = 0;
        self.anchor = None;
        self.adjust_first();
    }

    /// Выделить всё / снять выделение (`selectAll`).
    pub fn select_all(&mut self, enable: bool) {
        self.sel_start = 0;
        self.cur_pos = self.data.len();
        self.sel_end = if enable { self.data.len() } else { 0 };
        self.first_pos = 0;
        self.anchor = None;
        self.adjust_first();
    }

    fn has_selection(&self) -> bool {
        self.sel_start < self.sel_end
    }

    fn delete_selection(&mut self) {
        if self.has_selection() {
            self.data.drain(self.sel_start..self.sel_end);
            self.cur_pos = floor_boundary(&self.data, self.sel_start);
        }
        self.sel_start = 0;
        self.sel_end = 0;
    }

    fn selected_text(&self) -> String {
        self.data[self.sel_start..self.sel_end].iter().collect()
    }

    /// Ширина видимой части (без стрелок по краям).
    fn view_width(&self) -> usize {
        (self.vs.size.x - 2).max(1) as usize
    }

    /// Экранная ширина символов `from..to`.
    fn width_of(&self, from: usize, to: usize) -> usize {
        let text: String = self.data[from..to].iter().collect();
        if self.hidden() {
            graphemes(&text).count() * char_width(self.mask.unwrap())
        } else {
            crate::text::str_width(&text)
        }
    }

    /// Прокручивает текст так, чтобы курсор был виден.
    fn adjust_first(&mut self) {
        self.first_pos = floor_boundary(&self.data, self.first_pos);
        if self.cur_pos < self.first_pos {
            self.first_pos = self.cur_pos;
        }
        let w = self.view_width();
        // Два линейных прохода вместо пересчёта каждого суффикса и поиска
        // каждой следующей границы от начала всей строки.
        let text: String = self.data[self.first_pos..self.cur_pos].iter().collect();
        let mask_width = self.hidden().then(|| char_width(self.mask.unwrap()));
        let width = |cluster: &str| mask_width.unwrap_or_else(|| crate::text::grapheme_width(cluster));
        let mut remaining: usize = graphemes(&text).map(width).sum();
        for cluster in graphemes(&text) {
            if remaining < w {
                break;
            }
            remaining -= width(cluster);
            self.first_pos += cluster.chars().count();
        }
    }

    /// Обновляет выделение после перемещения курсора (с Shift — расширяет).
    fn move_cursor(&mut self, new_pos: usize, extend: bool) {
        let new_pos = floor_boundary(&self.data, new_pos);
        if extend {
            let a = *self.anchor.get_or_insert(if self.has_selection() {
                if self.cur_pos == self.sel_start {
                    self.sel_end
                } else {
                    self.sel_start
                }
            } else {
                self.cur_pos
            });
            self.sel_start = a.min(new_pos);
            self.sel_end = a.max(new_pos);
        } else {
            self.anchor = None;
            self.sel_start = 0;
            self.sel_end = 0;
        }
        self.cur_pos = new_pos;
        self.adjust_first();
    }

    /// Номер символа под экранной колонкой `x` (локальные координаты).
    fn pos_at(&self, x: i32) -> usize {
        let mut col = 1;
        let mut i = self.first_pos;
        while i < self.data.len() {
            let end = next_boundary(&self.data, i);
            let w = self.width_of(i, end) as i32;
            if x < col + w.max(1) {
                break;
            }
            col += w;
            i = end;
        }
        i
    }

    fn insert_str(&mut self, s: &str) {
        self.delete_selection();
        // Как в оригинале: флаг CURSOR_INS (блочный курсор) означает режим замены.
        let ins = self.vs.state & sf::CURSOR_INS == 0;
        let text: String = s.chars().filter(|c| !c.is_control()).collect();
        for g in graphemes(&text) {
            let replace = !ins && self.cur_pos < self.data.len() && !attaches_to_previous(&self.data[..self.cur_pos], g.chars().next().unwrap());
            let end = if replace { next_boundary(&self.data, self.cur_pos) } else { self.cur_pos };
            let count = g.chars().count();
            if self.data.len() - (end - self.cur_pos) + count > self.max_len {
                break;
            }
            self.data.splice(self.cur_pos..end, g.chars());
            self.cur_pos = ceil_boundary(&self.data, self.cur_pos + count);
        }
        self.adjust_first();
    }
}

impl InputLine {
    /// Клавиша в фокусе: движение, правка, буфер обмена, подсказки.
    /// `true` — клавиша обработана.
    fn handle_key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> bool {
        let shift = k.mods.shift;
        let plain = k.mods == Mods::NONE || k.mods == Mods::SHIFT;
        let has_hint = k.mods == Mods::NONE && self.suggestion().is_some();
        match k.key {
            Key::Right | Key::End if has_hint => self.accept_suggestion(),
            Key::Up | Key::Down if has_hint && self.suggestions().len() > 1 => {
                let n = self.suggestions().len();
                self.suggest_idx = if k.key == Key::Down { (self.suggest_idx + 1) % n } else { (self.suggest_idx + n - 1) % n };
                true
            }
            Key::Left if !k.mods.ctrl && !k.mods.alt => {
                self.move_cursor(prev_boundary(&self.data, self.cur_pos), shift);
                true
            }
            Key::Right if !k.mods.ctrl && !k.mods.alt => {
                self.move_cursor(next_boundary(&self.data, self.cur_pos), shift);
                true
            }
            Key::Left if k.mods.ctrl => {
                self.move_cursor(self.word_left(), shift);
                true
            }
            Key::Right if k.mods.ctrl => {
                self.move_cursor(self.word_right(), shift);
                true
            }
            Key::Home => {
                self.move_cursor(0, shift);
                true
            }
            Key::End => {
                self.move_cursor(self.data.len(), shift);
                true
            }
            Key::Backspace if plain => {
                if self.has_selection() {
                    self.delete_selection();
                } else if self.cur_pos > 0 {
                    let start = prev_boundary(&self.data, self.cur_pos);
                    self.data.drain(start..self.cur_pos);
                    self.cur_pos = floor_boundary(&self.data, start);
                }
                self.anchor = None;
                self.adjust_first();
                true
            }
            Key::Del if k.mods == Mods::NONE => {
                if self.has_selection() {
                    self.delete_selection();
                } else if self.cur_pos < self.data.len() {
                    let end = next_boundary(&self.data, self.cur_pos);
                    self.data.drain(self.cur_pos..end);
                    self.cur_pos = floor_boundary(&self.data, self.cur_pos);
                }
                self.anchor = None;
                self.adjust_first();
                true
            }
            Key::Del if shift => {
                // Shift+Del — вырезать.
                if self.has_selection() {
                    self.copy_selection(ctx);
                    self.delete_selection();
                    self.adjust_first();
                }
                true
            }
            Key::Ins if k.mods.ctrl => {
                if self.has_selection() {
                    self.copy_selection(ctx);
                }
                true
            }
            Key::Ins if shift => {
                let s = ctx.clipboard.get();
                self.insert_str(&s);
                true
            }
            Key::Ins if k.mods == Mods::NONE => {
                // Переключение вставка/замена; в режиме замены курсор — блок.
                self.vs.state ^= sf::CURSOR_INS;
                true
            }
            Key::Char(c) if k.mods.ctrl && !k.mods.alt => match c.to_ascii_lowercase() {
                'c' => {
                    if self.has_selection() {
                        self.copy_selection(ctx);
                    }
                    true
                }
                'x' => {
                    if self.has_selection() {
                        self.copy_selection(ctx);
                        self.delete_selection();
                        self.adjust_first();
                    }
                    true
                }
                'v' => {
                    let s = ctx.clipboard.get();
                    self.insert_str(&s);
                    true
                }
                'y' => {
                    // Ctrl+Y — очистить строку.
                    self.data.clear();
                    self.move_cursor(0, false);
                    true
                }
                _ => false,
            },
            Key::Char(c) if !k.mods.ctrl && !k.mods.alt => {
                let mut tmp = [0u8; 4];
                self.insert_str(c.encode_utf8(&mut tmp));
                self.anchor = None;
                self.sel_start = 0;
                self.sel_end = 0;
                true
            }
            _ => false,
        }
    }

    /// Ctrl+← — начало предыдущего слова (в пароле — начало строки).
    fn word_left(&self) -> usize {
        let mut p = if self.hidden() { 0 } else { self.cur_pos };
        while p > 0 && self.data[prev_boundary(&self.data, p)] == ' ' {
            p = prev_boundary(&self.data, p);
        }
        while p > 0 && self.data[prev_boundary(&self.data, p)] != ' ' {
            p = prev_boundary(&self.data, p);
        }
        p
    }

    /// Ctrl+→ — начало следующего слова (в пароле — конец строки).
    fn word_right(&self) -> usize {
        let mut p = if self.hidden() { self.data.len() } else { self.cur_pos };
        let n = self.data.len();
        while p < n && self.data[p] != ' ' {
            p = next_boundary(&self.data, p);
        }
        while p < n && self.data[p] == ' ' {
            p = next_boundary(&self.data, p);
        }
        p
    }
}

impl View for InputLine {
    fn size_hint(&self) -> Option<crate::Point> {
        Some(crate::Point::new(self.max_len.min(28) as i32 + 2, 1))
    }
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }
    crate::impl_view_basics!();

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.first_pos = 0;
        self.adjust_first();
        self.vs.set_cursor(1 + self.width_of(self.first_pos, self.cur_pos) as i32, 0);
    }

    /// Порт `TInputLine::draw`.
    fn draw(&self, dc: &mut DrawCtx) {
        let color = if self.vs.is_focused() { dc.color(2) } else { dc.color(1) };
        let w = self.vs.size.x.max(0) as usize;
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', color, w);
        let visible = self.visible_text();
        b.move_str_limited(1, &visible, color, w.saturating_sub(2));
        // Автодополнение: продолжение варианта бледным цветом после текста.
        if self.vs.is_focused() {
            if let Some(s) = self.suggestion() {
                let rest: String = s.chars().skip(self.data.len()).collect();
                let x = 1 + self.width_of(self.first_pos.min(self.data.len()), self.data.len());
                let dim = if crate::color::is_fg256(color) { crate::color::with_fg256(color, 245) } else { crate::color::with_fore(color, 8) };
                if x + 1 < w {
                    b.move_str_limited(x, &rest, dim, w - 1 - x);
                }
            }
        }
        // Стрелка вправо — есть невидимый текст справа.
        if self.width_of(self.first_pos.min(self.data.len()), self.data.len()) > self.view_width() {
            b.move_char(w - 1, RIGHT_ARROW, dc.color(4), 1);
        }
        if self.vs.is_selected() {
            if self.first_pos > 0 {
                b.move_char(0, LEFT_ARROW, dc.color(4), 1);
            }
            // Подсветка выделения.
            if self.has_selection() {
                let l = self.sel_start.max(self.first_pos);
                let r = self.sel_end;
                if l < r {
                    let x0 = 1 + self.width_of(self.first_pos, l);
                    let x1 = (1 + self.width_of(self.first_pos, r)).min(w.saturating_sub(1));
                    if x1 > x0 {
                        b.move_char(x0, '\0', dc.color(3), x1 - x0);
                    }
                }
            }
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        palettes::INPUT_LINE
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        // При получении фокуса весь текст выделяется (как в оригинале).
        if flag & sf::SELECTED != 0 {
            self.select_all(enable);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let id = self.vs.id;
        match ev {
            Event::MouseDown(m) => {
                let x = self.vs.make_local(m.pos).x;
                if m.double {
                    self.select_all(true);
                } else {
                    let p = self.pos_at(x);
                    self.anchor = Some(p);
                    self.move_cursor(p, false);
                    self.anchor = Some(p);
                    ctx.grab_mouse(id);
                }
                ev.clear();
            }
            Event::MouseMove(m) | Event::MouseAuto(m) if ctx.mouse_grabbed_by(id) => {
                let x = self.vs.make_local(m.pos).x;
                // Автопрокрутка при выходе мыши за края.
                if x < 1 && self.first_pos > 0 {
                    self.first_pos = prev_boundary(&self.data, self.first_pos);
                }
                let p = if x >= self.vs.size.x - 1 { next_boundary(&self.data, self.cur_pos) } else { self.pos_at(x) };
                self.move_cursor(p, true);
                ev.clear();
            }
            Event::MouseUp(_) if ctx.mouse_grabbed_by(id) => {
                ctx.release_mouse();
                ev.clear();
            }
            Event::Broadcast(m) => match (&m.command, &m.info) {
                // Кнопка нажата или фокус ушёл — запомнить в истории (как `THistory`).
                (&cm::RECORD_HISTORY, Info::None) => self.record_history(),
                (&cm::RECORD_HISTORY, Info::Id(x)) if *x == id => self.record_history(),
                (&cm::RELEASED_FOCUS, Info::Id(x)) if *x == id => self.record_history(),
                // Выбор из окна истории.
                (&cm::HISTORY_SET, Info::Text { id: target, text }) if *target == id => {
                    let t = text.clone();
                    self.set_text(&t);
                    ev.clear();
                }
                _ => {}
            },
            Event::Paste(text) if self.vs.is_focused() => {
                let text: String = text.chars().filter(|c| !c.is_control()).collect();
                if !text.is_empty() {
                    let saved = self.snapshot();
                    self.insert_str(&text);
                    self.suggest_idx = 0;
                    self.check_valid(false, &saved);
                }
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() => {
                let k = *k;
                let saved = self.snapshot();
                let deleting = matches!(k.key, Key::Backspace | Key::Del)
                    || (k.mods.ctrl && matches!(k.key, Key::Char('x') | Key::Char('X') | Key::Char('y') | Key::Char('Y')));
                let handled = self.handle_key(k, ctx);
                if handled {
                    if self.data != saved.data {
                        self.suggest_idx = 0;
                        self.check_valid(deleting, &saved);
                    }
                    ev.clear();
                }
            }
            _ => {}
        }
        // Курсор: позиция в строке. Режим вставки — обычный курсор,
        // режим замены — блочный (флаг CURSOR_INS переключается клавишей Ins).
        self.adjust_first();
        let x = 1 + self.width_of(self.first_pos.min(self.cur_pos), self.cur_pos) as i32;
        self.vs.set_cursor(x, 0);
    }

    /// `TInputLine::valid`: при ошибке показывается сообщение валидатора
    /// и фокус возвращается в строку ввода.
    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        let v = match &self.validator {
            Some(v) => v,
            None => return true,
        };
        if command == cm::VALID {
            return v.status_ok();
        }
        if command == cm::CANCEL || v.is_valid(&self.text()) {
            return true;
        }
        let msg = v.error_message();
        let dlg = crate::widgets::msgbox::build_message_box(
            Rect::new(0, 0, 40, 9),
            &msg,
            crate::widgets::msgbox::mf::ERROR | crate::widgets::msgbox::mf::OK_BUTTON,
        );
        ctx.exec(Box::new(dlg), None, 0);
        ctx.focus(self.vs.id);
        false
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::Str(self.text())
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Str(s) = value {
            self.set_text(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::KeyEvent;

    #[test]
    fn viewport_matches_reference_for_unicode_masks_and_sizes() {
        for text in ["", "ascii words 012345", "е\u{301}👩🏽‍💻🇷🇺1️⃣abc", "\u{301}\u{200d}\r\na界\u{301}🇦🇧🇨"] {
            let chars: Vec<_> = text.chars().collect();
            let cursors: Vec<_> = std::iter::once(0).chain(crate::text::grapheme_ranges(&chars).map(|r| r.end)).collect();
            for width in [0, 1, 2, 3, 7, 18, 40] {
                for mask in [None, Some('•'), Some('界'), Some('\u{301}')] {
                    for reveal in [false, true] {
                        let mut il = InputLine::new(Rect::new(0, 0, width, 1), 100);
                        il.data = chars.clone();
                        il.mask = mask;
                        il.reveal = reveal;
                        for &cursor in &cursors {
                            for first in 0..chars.len() + 2 {
                                il.cur_pos = cursor;
                                il.first_pos = first;
                                let mut expected = floor_boundary(&chars, first).min(cursor);
                                while expected < cursor && il.width_of(expected, cursor) >= il.view_width() {
                                    expected = next_boundary(&chars, expected);
                                }
                                il.adjust_first();
                                assert_eq!(
                                    il.first_pos, expected,
                                    "{text:?}, width={width}, mask={mask:?}, reveal={reveal}, cursor={cursor}, first={first}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    fn focused(il: InputLine) -> InputLine {
        let mut il = il;
        il.vs.state |= sf::SELECTED | sf::FOCUSED | sf::ACTIVE;
        il
    }

    fn key(il: &mut InputLine, ctx: &mut Ctx, k: Key, mods: Mods) {
        let mut ev = Event::KeyDown(KeyEvent::new(k, mods));
        il.handle_event(&mut ev, ctx);
    }

    fn typ(il: &mut InputLine, ctx: &mut Ctx, s: &str) {
        for c in s.chars() {
            key(il, ctx, Key::Char(c), Mods::NONE);
        }
    }

    #[test]
    fn rejected_key_and_paste_restore_selection_and_scroll() {
        struct RejectX;
        impl Validator for RejectX {
            fn is_valid_input(&self, text: &mut String, _: bool) -> bool {
                !text.contains('x')
            }
            fn error_message(&self) -> String {
                "Недопустимый символ".into()
            }
        }
        for mut event in [Event::Paste("x".into()), Event::KeyDown(KeyEvent::new(Key::Char('x'), Mods::NONE))] {
            let mut ctx = Ctx::new();
            let mut il = focused(InputLine::new(Rect::new(0, 0, 8, 1), 40).with_validator(RejectX));
            il.set_text("длинная строка е\u{301}");
            il.set_cursor_pos(il.cursor_pos());
            key(&mut il, &mut ctx, Key::Left, Mods::SHIFT);
            let cursor = il.cursor_pos();
            let first = il.first_pos;
            let visible = il.visible_text();
            assert_eq!(il.selected_text(), "е\u{301}");
            assert!(first > 0);
            il.handle_event(&mut event, &mut ctx);
            assert_eq!(il.text(), "длинная строка е\u{301}");
            assert_eq!(il.selected_text(), "е\u{301}");
            assert_eq!(il.cursor_pos(), cursor);
            assert_eq!(il.first_pos, first);
            assert_eq!(il.visible_text(), visible);
        }
    }

    #[test]
    fn password_masks_and_blocks_copy() {
        let mut ctx = Ctx::new();
        let mut il = focused(InputLine::new(Rect::new(0, 0, 12, 1), 20).password());
        typ(&mut il, &mut ctx, "сек рет");
        assert_eq!(il.text(), "сек рет");
        assert!(il.is_password());
        ctx.clipboard.set("было");
        il.select_all(true);
        key(&mut il, &mut ctx, Key::Char('c'), Mods::CTRL);
        assert_eq!(ctx.clipboard.get(), "было", "пароль не копируется");
        // Ctrl+← в пароле — сразу к началу (не выдаёт пробел).
        il.set_cursor_pos(7);
        key(&mut il, &mut ctx, Key::Left, Mods::CTRL);
        assert_eq!(il.cursor_pos(), 0);
        assert_eq!(il.visible_text(), "•••••••");
        il.reveal = true;
        assert_eq!(il.visible_text(), "сек рет");
    }

    #[test]
    fn suggestions_accept_and_cycle() {
        let mut ctx = Ctx::new();
        let mut il = focused(InputLine::new(Rect::new(0, 0, 30, 1), 40).with_suggestions(&["Москва", "Мурманск", "Минск", "Омск"]));
        typ(&mut il, &mut ctx, "м");
        assert_eq!(il.suggestions(), vec!["Москва", "Мурманск", "Минск"]);
        assert_eq!(il.suggestion().as_deref(), Some("Москва"));
        key(&mut il, &mut ctx, Key::Down, Mods::NONE);
        assert_eq!(il.suggestion().as_deref(), Some("Мурманск"));
        key(&mut il, &mut ctx, Key::Up, Mods::NONE);
        key(&mut il, &mut ctx, Key::Up, Mods::NONE);
        assert_eq!(il.suggestion().as_deref(), Some("Минск"));
        // Новая буква — снова первый подходящий вариант.
        typ(&mut il, &mut ctx, "у");
        assert_eq!(il.suggestion().as_deref(), Some("Мурманск"));
        key(&mut il, &mut ctx, Key::Right, Mods::NONE);
        assert_eq!(il.text(), "Мурманск");
        assert_eq!(il.cursor_pos(), 8);
        assert_eq!(il.suggestion(), None, "полное совпадение — без подсказки");
        // Без подсказки → двигает курсор как обычно.
        key(&mut il, &mut ctx, Key::Home, Mods::NONE);
        key(&mut il, &mut ctx, Key::Right, Mods::NONE);
        assert_eq!(il.cursor_pos(), 1);
    }

    #[test]
    fn grapheme_navigation_delete_and_limit() {
        let mut il = focused(InputLine::new(Rect::new(0, 0, 20, 1), 40));
        let mut ctx = Ctx::default();
        il.set_text("е\u{301}👩🏽‍💻🇷🇺");
        il.set_cursor_pos(0);
        key(&mut il, &mut ctx, Key::Right, Mods::SHIFT);
        assert_eq!(il.selected_text(), "е\u{301}");
        key(&mut il, &mut ctx, Key::Del, Mods::NONE);
        assert_eq!(il.text(), "👩🏽‍💻🇷🇺");
        il.set_cursor_pos(il.data.len());
        key(&mut il, &mut ctx, Key::Backspace, Mods::NONE);
        assert_eq!(il.text(), "👩🏽‍💻");
        assert_eq!(il.pos_at(2), 0);
        assert_eq!(il.width_of(0, il.data.len()), 2);
        let mut short = InputLine::new(Rect::new(0, 0, 10, 1), 3);
        short.set_text("a👩🏽‍💻");
        assert_eq!(short.text(), "a", "предел не разрывает графему");
    }
}
