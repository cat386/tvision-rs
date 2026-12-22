//! Основа редактора: флаги поиска, позиция `Pos`, журнал правок,
//! сама структура `Editor`, её создание и доступ к тексту.

use std::cmp::{max, min};

use crate::color::palettes;
use crate::geometry::{Point, Rect};
use crate::view::{gf, of, sf, ViewId, ViewState};

/// Флаги поиска и замены (`efXXX`).
pub mod ef {
    pub const CASE_SENSITIVE: u16 = 0x0001;
    pub const WHOLE_WORDS_ONLY: u16 = 0x0002;
    pub const PROMPT_ON_REPLACE: u16 = 0x0004;
    pub const REPLACE_ALL: u16 = 0x0008;
    pub const DO_REPLACE: u16 = 0x0010;
    pub const BACKUP_FILES: u16 = 0x0100;
}

/// Ширина табуляции.
pub const TAB_SIZE: usize = 8;

/// Метки модальных окон, которые открывает редактор (для `exec_result`).
pub(super) mod tag {
    pub const FIND: u16 = 1;
    pub const REPLACE: u16 = 2;
    pub const PROMPT: u16 = 3;
    pub const SAVE_MODIFY: u16 = 4;
    pub const SAVE_AS: u16 = 5;
    pub const INFO: u16 = 6;
}

/// Позиция в тексте: номер строки и номер кодовой точки в строке.
/// Пользовательская навигация останавливается только на границах графем.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub const fn new(line: usize, col: usize) -> Self {
        Pos { line, col }
    }
}

/// Правка для отмены/повтора.
#[derive(Clone, Debug)]
pub(super) enum Edit {
    /// Вставлен `text` начиная с `at`.
    Insert { at: Pos, text: String },
    /// Удалён `text`, который начинался в `at`.
    Delete { at: Pos, text: String },
}

/// Запись в журнале отмены: несколько правок + положение курсора до них.
#[derive(Clone, Debug)]
pub(super) struct UndoRec {
    pub(super) edits: Vec<Edit>,
    pub(super) cursor_before: Pos,
    /// Можно ли «приклеить» следующий набранный символ к этой записи.
    pub(super) typing: bool,
}

/// Состояние префиксных клавиш WordStar (Ctrl+Q, Ctrl+K).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyState {
    Normal,
    Quick,
    Block,
}

/// Текстовый редактор (`TEditor`).
pub struct Editor {
    pub vs: ViewState,
    pub h_scroll: Option<ViewId>,
    pub v_scroll: Option<ViewId>,
    pub indicator: Option<ViewId>,
    pub(super) lines: Vec<Vec<char>>,
    /// Экранная ширина каждой строки (`col_to_x` конца строки). Обновляется
    /// там же, где меняются `lines`: в `set_text`, `raw_insert`, `raw_delete`.
    pub(super) widths: Vec<usize>,
    pub(super) tab_width: usize,
    /// Курсор.
    pub(super) cur: Pos,
    /// Второй конец выделения (если есть).
    pub(super) anchor: Option<Pos>,
    /// Прокрутка: x — экранный столбец, y — строка.
    pub delta: Point,
    /// Текст изменён.
    pub modified: bool,
    pub(super) read_only: bool,
    /// Режим замены (в оригинале — `overwrite`).
    pub overwrite: bool,
    /// Автоотступ (`autoIndent`).
    pub auto_indent: bool,
    /// Можно ли отменять правки (`canUndo`).
    pub can_undo: bool,
    pub(super) undo: Vec<UndoRec>,
    /// Сколько записей отмены добавлено всего (не меняется при обрезке
    /// старых записей — по нему видно, сколько добавила одна операция).
    pub(super) undo_serial: u64,
    pub(super) redo: Vec<UndoRec>,
    pub(super) key_state: KeyState,
    /// Строка поиска и замены и флаги `ef::*` (в оригинале — статические поля).
    pub find_str: String,
    pub replace_str: String,
    pub editor_flags: u16,
    /// Выделение мышью.
    pub(super) selecting: bool,
    /// Что последний раз было отправлено полосам и индикатору.
    pub(super) last_sync: Option<(Point, Point, Pos, bool)>,
    /// Желаемый экранный столбец при движении вверх/вниз.
    pub(super) goal_x: Option<usize>,
    /// Палитра (у `Memo` — своя).
    pub palette: &'static [u8],
    pub syntax_colors: super::SyntaxColors,
    pub(super) highlighter: Option<Box<dyn super::SyntaxHighlighter>>,
    pub(super) syntax_cache: std::cell::RefCell<super::syntax::SyntaxCache>,
    pub(super) revision: u64,
    pub(super) diagnostics: Vec<super::Diagnostic>,
}

impl Editor {
    /// Аналог `TEditor(bounds, hScrollBar, vScrollBar, indicator, bufSize)`.
    pub fn new(bounds: Rect, h_scroll: Option<ViewId>, v_scroll: Option<ViewId>, indicator: Option<ViewId>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        vs.options |= of::SELECTABLE;
        vs.state |= sf::CURSOR_VIS;
        Editor {
            vs,
            h_scroll,
            v_scroll,
            indicator,
            lines: vec![Vec::new()],
            widths: vec![0],
            tab_width: TAB_SIZE,
            cur: Pos::default(),
            anchor: None,
            delta: Point::default(),
            modified: false,
            read_only: false,
            overwrite: false,
            auto_indent: true,
            can_undo: true,
            undo: Vec::new(),
            undo_serial: 0,
            redo: Vec::new(),
            key_state: KeyState::Normal,
            find_str: String::new(),
            replace_str: String::new(),
            editor_flags: ef::PROMPT_ON_REPLACE,
            selecting: false,
            last_sync: None,
            goal_x: None,
            palette: palettes::EDITOR,
            syntax_colors: super::SyntaxColors::default(),
            highlighter: None,
            syntax_cache: Default::default(),
            revision: 0,
            diagnostics: Vec::new(),
        }
    }

    /// Запретить правки через интерфейс, сохранив навигацию и копирование.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Шаг табуляции в экранных ячейках.
    pub fn tab_width(&self) -> usize {
        self.tab_width
    }

    /// Изменить шаг табуляции (1–16), сохранив текст, выделение и историю правок.
    pub fn set_tab_width(&mut self, width: usize) {
        let width = width.clamp(1, 16);
        if self.tab_width == width {
            return;
        }
        self.tab_width = width;
        for line in 0..self.lines.len() {
            if self.lines[line].contains(&'\t') {
                self.widths[line] = self.line_width(line);
            }
        }
        self.last_sync = None;
        self.goal_x = None;
        self.track_cursor(false);
    }

    // ------------------------------------------------------------------
    // Доступ к тексту
    // ------------------------------------------------------------------

    /// Весь текст (строки через `\n`).
    pub fn text(&self) -> String {
        let mut s = String::new();
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 {
                s.push('\n');
            }
            s.extend(l.iter());
        }
        s
    }

    /// Заменить весь текст (сбрасывает отмену и флаг изменения).
    pub fn set_text(&mut self, s: &str) {
        self.text_changed(0);
        self.lines = split_lines(s);
        self.widths = (0..self.lines.len()).map(|l| self.line_width(l)).collect();
        self.cur = Pos::default();
        self.anchor = None;
        self.delta = Point::default();
        self.undo.clear();
        self.redo.clear();
        self.modified = false;
        self.last_sync = None;
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Текст строки.
    pub fn line(&self, i: usize) -> String {
        self.lines.get(i).map(|l| l.iter().collect()).unwrap_or_default()
    }

    pub fn cursor(&self) -> Pos {
        self.cur
    }

    /// Выделение (начало, конец), если оно непустое.
    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        if a == self.cur {
            return None;
        }
        Some((min(a, self.cur), max(a, self.cur)))
    }

    /// Выделенный текст.
    pub fn selected_text(&self) -> String {
        match self.selection() {
            Some((a, b)) => self.text_range(a, b),
            None => String::new(),
        }
    }

    /// Выделить диапазон и поставить курсор в его конец (`setSelect`).
    pub fn set_select(&mut self, from: Pos, to: Pos) {
        use crate::text::{ceil_boundary, floor_boundary};
        let (from, to) = (self.clamp(from), self.clamp(to));
        if from == to {
            self.cur = Pos::new(to.line, floor_boundary(&self.lines[to.line], to.col));
            self.anchor = None;
        } else {
            let (a, b) = (min(from, to), max(from, to));
            let a = Pos::new(a.line, floor_boundary(&self.lines[a.line], a.col));
            let b = Pos::new(b.line, ceil_boundary(&self.lines[b.line], b.col));
            (self.anchor, self.cur) = if from < to { (Some(a), b) } else { (Some(b), a) };
        }
    }

    pub(super) fn clamp(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len() - 1);
        Pos::new(line, p.col.min(self.lines[line].len()))
    }

    /// Текст между двумя позициями.
    pub(super) fn text_range(&self, a: Pos, b: Pos) -> String {
        let mut s = String::new();
        if a.line == b.line {
            s.extend(&self.lines[a.line][a.col..b.col]);
            return s;
        }
        s.extend(&self.lines[a.line][a.col..]);
        for line in &self.lines[a.line + 1..b.line] {
            s.push('\n');
            s.extend(line);
        }
        s.push('\n');
        s.extend(&self.lines[b.line][..b.col]);
        s
    }
}

/// Разбивает текст на строки (понимает `\n`, `\r\n` и `\r`).
fn split_lines(s: &str) -> Vec<Vec<char>> {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    s.split('\n').map(|l| l.chars().collect()).collect()
}
