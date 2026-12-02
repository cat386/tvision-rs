//! Палитра команд (`CommandPalette`): поиск любой команды программы по
//! названию.
//!
//! ```text
//!        ╔═[■]═══════════ Команды ═══════════════╗
//!        ║ › сохр█                               ║   ← строка поиска
//!        ║─────────────────────────────── 3 / 24 ║   ← найдено / всего
//!        ║ Файл › Сохранить                   F2 ║   ← курсор
//!        ║ Файл › Сохранить как…                 ║
//!        ║ Файл › Сохранить всё                  ║
//!        ╚═══════════════════════════════════════╝
//! ```
//!
//! Палитра собирает команды из меню и строки состояния программы, поэтому
//! отдельно описывать их не нужно. Рядом с командой показана её клавиша,
//! так что палитра заодно учит горячим клавишам. Запрещённые сейчас
//! команды (`Ctx::disable_command`) в список не попадают.
//!
//! Поиск «нечёткий»: буквы запроса должны встретиться в названии по
//! порядку, но не обязательно подряд — «схк» находит «**С**о**х**ранить
//! **к**ак». Выше оказываются совпадения в начале слов и подряд идущие
//! буквы. Если набрано в другой раскладке («ыфму» вместо «save»), палитра
//! попробует и её. Недавно выполненные команды стоят первыми.
//!
//! Подключение — одна команда `cm::COMMAND_PALETTE`: программа открывает
//! палитру сама и выполняет выбранную команду.
//!
//! ```no_run
//! use tvision::*;
//!
//! let status = vec![StatusDef::all(vec![
//!     StatusItem::new("~Ctrl+P~ Команды", kb::ctrl('P'), cm::COMMAND_PALETTE),
//!     StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
//! ])];
//! ```
//!
//! Палитру можно открыть и вручную — [`CommandPalette::open`] (команды из
//! меню и строки состояния) или [`CommandPalette::open_with`] (свой
//! список, например «последние файлы» или «перейти к окну»).

use std::cell::RefCell;

use crate::boxdraw;
use crate::color::{self, Attr};
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::layout::{Policy, SizePolicy};
use crate::locale::tr;
use crate::program::Program;
use crate::text::{str_width, strip_tildes, swap_layout};
use crate::view::{of, sf, Ctx, DrawCtx, View, ViewState};
use crate::widgets::menu::{Menu, MenuBar, MenuItem};
use crate::widgets::statusline::{StatusDef, StatusLine};
use crate::widgets::Dialog;

/// Цвета палитры — номера цветов **диалога**:
/// 1 — строка поиска (как строка ввода), 2 — пункт списка, 3 — пункт под
/// курсором (при фокусе), 4 — совпавшие буквы (цвет горячих букв: берётся
/// только цвет текста, фон — от пункта), 5 — линия и счётчик (как
/// разделитель списка), 6 — раздел меню перед названием (приглушённо).
pub const COMMAND_PALETTE_COLORS: &[u8] = b"\x13\x1A\x1B\x12\x1D\x1F";

/// Сколько недавних команд помнит палитра.
const RECENT_MAX: usize = 8;

/// Разделитель между разделом меню и названием команды.
const PATH_SEP: &str = " › ";

thread_local! {
    /// Недавно выбранные в палитре команды (последняя — первой). Общие
    /// для всех палитр потока: программа в tvision однопоточная.
    static RECENT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// Запомнить, что команду только что выбрали.
fn remember(command: u16) {
    RECENT.with(|r| {
        let mut r = r.borrow_mut();
        r.retain(|&c| c != command);
        r.insert(0, command);
        r.truncate(RECENT_MAX);
    });
}

/// Место команды в списке недавних (0 — самая свежая).
fn recent_rank(command: u16) -> Option<usize> {
    RECENT.with(|r| r.borrow().iter().position(|&c| c == command))
}

/// Команда в палитре.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteCommand {
    /// Название без тильд: «Сохранить как…».
    pub title: String,
    /// Раздел: путь в меню («Файл», «Окно › Расположить») или пусто.
    pub category: String,
    /// Номер команды, которая уйдёт программе.
    pub command: u16,
    /// Подпись клавиши: «F2», «Ctrl+S» или пусто.
    pub key: String,
}

impl PaletteCommand {
    /// Команда без раздела и клавиши.
    pub fn new(title: &str, command: u16) -> Self {
        PaletteCommand { title: strip_tildes(title), category: String::new(), command, key: String::new() }
    }

    /// Задать раздел.
    pub fn category(mut self, c: &str) -> Self {
        self.category = strip_tildes(c);
        self
    }

    /// Задать подпись клавиши.
    pub fn key(mut self, k: &str) -> Self {
        self.key = k.to_string();
        self
    }

    /// Текст, по которому идёт поиск и который виден в списке:
    /// «Раздел › Название».
    pub fn label(&self) -> String {
        if self.category.is_empty() {
            self.title.clone()
        } else {
            format!("{}{}{}", self.category, PATH_SEP, self.title)
        }
    }
}

/// Все команды меню (с подменю) в порядке пунктов. Раздел — путь
/// подменю, клавиша — подпись пункта (`param`) или имя клавиши.
pub fn commands_from_menu(menu: &Menu) -> Vec<PaletteCommand> {
    fn walk(menu: &Menu, path: &str, out: &mut Vec<PaletteCommand>) {
        for it in &menu.items {
            match it {
                MenuItem::Command { name, command, key, param, .. } => {
                    let k = if !param.is_empty() { param.clone() } else { key.map(|k| k.name()).unwrap_or_default() };
                    out.push(PaletteCommand::new(name, *command).category(path).key(&k));
                }
                MenuItem::SubMenu { name, menu, .. } => {
                    let name = strip_tildes(name);
                    let sub = if path.is_empty() { name } else { format!("{path}{PATH_SEP}{name}") };
                    walk(menu, &sub, out);
                }
                MenuItem::Separator => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(menu, "", &mut out);
    out
}

/// Команды строки состояния. Пункт `"~Alt+X~ Выход"` даёт команду
/// «Выход» с клавишей «Alt+X»; пункт только из клавиши (`"~F10~"`)
/// пропускается — у него нет названия.
pub fn commands_from_status(defs: &[StatusDef]) -> Vec<PaletteCommand> {
    let mut out = Vec::new();
    for item in defs.iter().flat_map(|d| &d.items) {
        // Часть в тильдах — подпись клавиши, остальное — название.
        let mut key = String::new();
        let mut title = String::new();
        for (i, part) in item.text.split('~').enumerate() {
            if i % 2 == 1 {
                key.push_str(part);
            } else {
                title.push_str(part);
            }
        }
        let title = title.trim();
        if !title.is_empty() {
            out.push(PaletteCommand::new(title, item.command).key(key.trim()));
        }
    }
    out
}

/// Результат нечёткого сравнения.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Чем больше, тем лучше совпадение.
    pub score: i32,
    /// Номера символов текста (не байтов), совпавших с буквами запроса.
    pub positions: Vec<usize>,
}

/// Нечёткое сравнение: все буквы `query` (без учёта регистра, пробелы
/// пропускаются) должны встретиться в `text` по порядку. `None` — не
/// встретились.
///
/// Очки: за каждую букву, больше — за букву в начале слова и за буквы
/// подряд, меньше — за пропуски между буквами и за позднее начало.
/// Пустой запрос подходит к любому тексту с нулём очков.
///
/// ```
/// use tvision::widgets::cmdpalette::fuzzy_match;
/// let m = fuzzy_match("схк", "Сохранить как").unwrap();
/// assert_eq!(m.positions, vec![0, 2, 10]);
/// assert!(fuzzy_match("сохр", "Сохранить").unwrap().score > fuzzy_match("сохр", "Список рисунков").map_or(0, |m| m.score));
/// assert!(fuzzy_match("xyz", "Сохранить").is_none());
/// ```
pub fn fuzzy_match(query: &str, text: &str) -> Option<FuzzyMatch> {
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).map(lower).collect();
    if q.is_empty() {
        return Some(FuzzyMatch { score: 0, positions: Vec::new() });
    }
    let orig: Vec<char> = text.chars().collect();
    let t: Vec<char> = orig.iter().map(|&c| lower(c)).collect();
    // Начало слова: первый символ, после не буквы/цифры или «горб»
    // верблюжьего регистра (saveAs).
    let word_start = |i: usize| i == 0 || !orig[i - 1].is_alphanumeric() || (orig[i - 1].is_lowercase() && orig[i].is_uppercase());

    let mut best: Option<FuzzyMatch> = None;
    // Пробуем каждое вхождение первой буквы как начало и берём лучшее:
    // «ок» в «Открыть окно» лучше совпадает со вторым словом.
    //
    // От каждого начала — две попытки: «буквы в начале слов, если есть»
    // (так «сх» в «Сохранить как» не цепляется за середину слова) и
    // «самая ранняя буква» (первая попытка может не найти всех букв там,
    // где вторая найдёт).
    let attempt = |start: usize, prefer_words: bool| -> Option<Vec<usize>> {
        let mut positions = vec![start];
        let mut i = start + 1;
        for &qc in &q[1..] {
            let earliest = (i..t.len()).find(|&j| t[j] == qc);
            let at_word = if prefer_words { (i..t.len()).find(|&j| t[j] == qc && word_start(j)) } else { None };
            let j = at_word.or(earliest)?;
            positions.push(j);
            i = j + 1;
        }
        Some(positions)
    };
    let starts = (0..t.len()).filter(|&i| t[i] == q[0]);
    for positions in starts.flat_map(|s| [attempt(s, true), attempt(s, false)]).flatten() {
        let start = positions[0];
        let mut score = 0;
        for (k, &p) in positions.iter().enumerate() {
            score += 10;
            if word_start(p) {
                score += 8;
            }
            if k > 0 {
                let gap = p - positions[k - 1] - 1;
                if gap == 0 {
                    score += 6;
                } else {
                    score -= gap.min(5) as i32;
                }
            }
        }
        score -= (start as i32).min(10) / 2;
        if t.iter().zip(&q).all(|(a, b)| a == b) && t.len() >= q.len() {
            score += 15; // текст начинается с запроса
        }
        if best.as_ref().is_none_or(|b| score > b.score) {
            best = Some(FuzzyMatch { score, positions });
        }
    }
    best
}

/// Сравнение с учётом раскладки: если запрос не подходит как есть,
/// пробуем его же, набранный в другой раскладке.
fn match_any_layout(query: &str, text: &str) -> Option<FuzzyMatch> {
    fuzzy_match(query, text).or_else(|| {
        let swapped: String = query.chars().map(swap_layout).collect();
        // Небольшой штраф: точное совпадение раскладки — выше.
        fuzzy_match(&swapped, text).map(|m| FuzzyMatch { score: m.score - 5, ..m })
    })
}

/// Представление палитры: строка поиска, линия со счётчиком и список.
/// Обычно живёт в диалоге, который создаёт [`CommandPalette::open_with`];
/// его можно вставить и в свой диалог — тогда Enter (или двойной щелчок)
/// посылает `cm::OK`, а выбранную команду даёт [`CommandPalette::selected`].
pub struct CommandPalette {
    pub vs: ViewState,
    /// Все команды.
    commands: Vec<PaletteCommand>,
    /// Строка поиска.
    query: String,
    /// Подходящие команды: номер в `commands` и совпавшие символы метки.
    shown: Vec<(usize, Vec<usize>)>,
    /// Пункт под курсором (номер в `shown`).
    focused: usize,
    /// Первый видимый пункт.
    top: usize,
}

impl CommandPalette {
    /// Палитра в прямоугольнике `bounds` со списком команд `commands`.
    pub fn new(bounds: Rect, commands: Vec<PaletteCommand>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        // Курсор — в конце строки поиска.
        vs.show_cursor();
        let mut p = CommandPalette { vs, commands, query: String::new(), shown: Vec::new(), focused: 0, top: 0 };
        p.refilter();
        p
    }

    /// Строка поиска.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Задать строку поиска (например, начать с уже набранного).
    pub fn set_query(&mut self, q: &str) {
        self.query = q.to_string();
        self.refilter();
    }

    /// Команда под курсором (`None` — ничего не найдено).
    pub fn selected(&self) -> Option<&PaletteCommand> {
        self.shown.get(self.focused).map(|(i, _)| &self.commands[*i])
    }

    /// Сколько команд подходит к запросу.
    pub fn shown_count(&self) -> usize {
        self.shown.len()
    }

    /// Названия подходящих команд по порядку (для тестов и отладки).
    pub fn shown_labels(&self) -> Vec<String> {
        self.shown.iter().map(|(i, _)| self.commands[*i].label()).collect()
    }

    /// Пересчитать список под запрос: курсор — на лучший пункт.
    fn refilter(&mut self) {
        let mut found: Vec<(i32, usize, Vec<usize>)> = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let m = match_any_layout(&self.query, &c.label())?;
                // Недавние команды — выше: при пустом запросе это
                // единственный порядок, при непустом — прибавка к очкам.
                let bonus = recent_rank(c.command).map(|r| (RECENT_MAX - r) as i32 * if self.query.is_empty() { 100 } else { 2 }).unwrap_or(0);
                Some((m.score + bonus, i, m.positions))
            })
            .collect();
        // Устойчивая сортировка: при равных очках — порядок меню.
        found.sort_by_key(|a| std::cmp::Reverse(a.0));
        self.shown = found.into_iter().map(|(_, i, p)| (i, p)).collect();
        self.focused = 0;
        self.top = 0;
    }

    /// Высота списка (строк под строкой поиска и линией).
    fn list_height(&self) -> usize {
        (self.vs.size.y - 2).max(0) as usize
    }

    /// Поставить курсор на пункт `i` и прокрутить список, чтобы он был виден.
    fn focus_item(&mut self, i: isize) {
        if self.shown.is_empty() {
            return;
        }
        let i = i.clamp(0, self.shown.len() as isize - 1) as usize;
        self.focused = i;
        let h = self.list_height().max(1);
        if i < self.top {
            self.top = i;
        } else if i >= self.top + h {
            self.top = i + 1 - h;
        }
    }

    /// Нарисовать один пункт в буфер шириной `w`.
    fn draw_item(&self, b: &mut DrawBuffer, w: usize, item: usize, cur: bool, dc: &DrawCtx) {
        let (idx, ref pos) = self.shown[item];
        let cmd = &self.commands[idx];
        let base = if cur { dc.color(3) } else { dc.color(2) };
        // Совпавшие буквы: цвет текста — от горячих букв, фон — от пункта.
        let hot = dc.color(4);
        let mark = if hot & color::FG_256 != 0 { color::with_fg256(base, color::fg256(hot)) } else { color::with_fore(base, color::fore(hot)) };
        // Раздел — приглушённо (кроме пункта под курсором: там важна
        // читаемость, а не оттенки).
        let dim: Attr = if cur { base } else { color::with_fore(base, color::fore(dc.color(6))) };
        let cat_len = if cmd.category.is_empty() { 0 } else { cmd.category.chars().count() + PATH_SEP.chars().count() };
        b.move_char(0, ' ', base, w);
        // Клавиша справа; название обрезается, чтобы не наехать на неё.
        let key_w = str_width(&cmd.key);
        let text_max = w.saturating_sub(key_w + 3);
        let mut x = 1;
        for (k, ch) in cmd.label().chars().enumerate() {
            let cw = crate::text::char_width(ch);
            if x + cw > 1 + text_max {
                break;
            }
            let attr = if pos.contains(&k) {
                mark
            } else if k < cat_len {
                dim
            } else {
                base
            };
            x += b.move_str(x, &ch.to_string(), attr);
        }
        if key_w > 0 && w > key_w + 1 {
            b.move_str(w - key_w - 1, &cmd.key, base);
        }
    }
}

impl View for CommandPalette {
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let size = self.vs.size;
        let w = size.x.max(0) as usize;
        let input = dc.color(1);
        let line = dc.color(5);
        // Строка поиска: «› запрос», курсор — после запроса.
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', input, w);
        b.move_str(1, "›", input);
        if self.query.is_empty() {
            // Подсказка вместо пустого поля.
            b.move_str(3, tr("Type to search"), color::with_fore(input, color::fore(dc.color(6))));
        } else {
            b.move_str_limited(3, &self.query, input, w.saturating_sub(4));
        }
        dc.write_line(0, 0, size.x, 1, &b);

        // Линия со счётчиком «найдено / всего».
        if size.y >= 2 {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, boxdraw::glyph([0, 0, 1, 1]), line, w);
            let count = format!(" {} / {} ", self.shown.len(), self.commands.len());
            let cw = str_width(&count);
            if w > cw + 1 {
                b.move_str(w - cw - 1, &count, line);
            }
            dc.write_line(0, 1, size.x, 1, &b);
        }

        // Список.
        let focused = self.vs.state & (sf::FOCUSED | sf::ACTIVE) == sf::FOCUSED | sf::ACTIVE;
        for row in 0..self.list_height() {
            let mut b = DrawBuffer::new(w);
            let item = self.top + row;
            if item < self.shown.len() {
                self.draw_item(&mut b, w, item, item == self.focused && focused, dc);
            } else {
                b.move_char(0, ' ', dc.color(2), w);
                if row == 0 && self.shown.is_empty() {
                    b.move_str(1, tr("No matching commands"), dc.color(2));
                }
            }
            dc.write_line(0, 2 + row as i32, size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        COMMAND_PALETTE_COLORS
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        crate::view::default_handle_event(&self.vs, ev, ctx);
        match ev {
            Event::KeyDown(k) => {
                let h = self.list_height().max(1) as isize;
                let f = self.focused as isize;
                match (k.key, k.mods) {
                    (Key::Up, Mods::NONE) => self.focus_item(f - 1),
                    (Key::Down, Mods::NONE) => self.focus_item(f + 1),
                    (Key::PgUp, Mods::NONE) => self.focus_item(f - h),
                    (Key::PgDn, Mods::NONE) => self.focus_item(f + h),
                    // В строке поиска нет курсора — Home/End листают список.
                    (Key::Home, _) => self.focus_item(0),
                    (Key::End, _) => self.focus_item(isize::MAX / 2),
                    (Key::Backspace, m) => {
                        if m.ctrl {
                            self.query.clear();
                        } else {
                            self.query.pop();
                        }
                        self.refilter();
                    }
                    (Key::Enter, Mods::NONE) => {
                        // Диалог закроется по `cm::OK` (в модальном режиме).
                        if self.selected().is_some() {
                            ctx.post_command(cm::OK, Info::None);
                        }
                    }
                    _ => match k.text_char() {
                        Some(c) => {
                            self.query.push(c);
                            self.refilter();
                        }
                        None => return,
                    },
                }
                ev.clear();
            }
            Event::MouseDown(m) => {
                let local = self.vs.make_local(m.pos);
                if local.y >= 2 {
                    let item = self.top + (local.y - 2) as usize;
                    if item < self.shown.len() {
                        self.focus_item(item as isize);
                        if m.double {
                            ctx.post_command(cm::OK, Info::None);
                        }
                    }
                }
                ev.clear();
            }
            Event::MouseWheel(m) => {
                let max_top = self.shown.len().saturating_sub(self.list_height());
                self.top = (self.top as isize + m.wheel as isize * 3).clamp(0, max_top as isize) as usize;
                ev.clear();
            }
            _ => {}
        }
        // Курсор — в конце запроса.
        let x = 3 + str_width(&self.query) as i32;
        self.vs.set_cursor(x.min(self.vs.size.x - 1), 0);
    }

    fn size_policy(&self) -> SizePolicy {
        SizePolicy::new(Policy::Expanding, Policy::Expanding)
    }

    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(40, 10))
    }
}

impl CommandPalette {
    /// Команды программы: из меню, затем из строки состояния (те, которых
    /// нет в меню), без запрещённых и без самой `cm::COMMAND_PALETTE`.
    pub fn collect(app: &Program) -> Vec<PaletteCommand> {
        let mut all = Vec::new();
        if let Some(bar) = app.menu_bar_id.and_then(|id| app.group.find::<MenuBar>(id)) {
            all.extend(commands_from_menu(&bar.menu));
        }
        if let Some(sl) = app.status_line_id.and_then(|id| app.group.find::<StatusLine>(id)) {
            for c in commands_from_status(&sl.defs) {
                match all.iter_mut().find(|m: &&mut PaletteCommand| m.command == c.command) {
                    // Команда уже есть в меню: возьмём из строки состояния
                    // клавишу, если у пункта меню её нет.
                    Some(m) if m.key.is_empty() => m.key = c.key,
                    Some(_) => {}
                    None => all.push(c),
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        all.retain(|c| c.command != cm::COMMAND_PALETTE && app.command_enabled(c.command) && seen.insert(c.label()));
        all
    }

    /// Открыть палитру с командами программы ([`CommandPalette::collect`]).
    /// Возвращает выбранную команду; выполнить её — дело вызывающего
    /// (программа на `cm::COMMAND_PALETTE` делает это сама).
    pub fn open(app: &mut Program) -> Option<u16> {
        let cmds = Self::collect(app);
        Self::open_with(app, cmds)
    }

    /// Открыть палитру со своим списком команд. Диалог встаёт по центру
    /// у верхнего края экрана (как в современных редакторах); ширина —
    /// до 64 клеток, высота — до 20 строк.
    pub fn open_with(app: &mut Program, commands: Vec<PaletteCommand>) -> Option<u16> {
        let screen = app.ctx.screen_size;
        let w = 64.min(screen.x - 4).max(20);
        let h = 20.min(screen.y - 4).max(6);
        let mut d = Dialog::new(Rect::new((screen.x - w) / 2, 1, (screen.x - w) / 2 + w, 1 + h), tr("Commands"));
        let pid = d.add(CommandPalette::new(Rect::new(1, 1, w - 1, h - 1), commands));
        let (code, d) = app.exec_dialog(d);
        let chosen = d.win.group.find::<CommandPalette>(pid).and_then(|p| p.selected()).map(|c| c.command);
        match (code, chosen) {
            (cm::OK, Some(c)) => {
                remember(c);
                Some(c)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{kb, KeyEvent};
    use crate::platform::HeadlessBackend;
    use crate::widgets::StatusItem;

    const CM_SAVE_ALL: u16 = 200;

    fn menu() -> Menu {
        Menu::new()
            .submenu(
                "~Ф~айл",
                Menu::new()
                    .item_key("~О~ткрыть…", cm::OPEN, kb::F3, "F3")
                    .item_key("~С~охранить", cm::SAVE, kb::f(2), "F2")
                    .item("Сохранить ~к~ак…", cm::SAVE_AS)
                    .item("Сохранить ~в~сё", CM_SAVE_ALL)
                    .separator()
                    .item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
            )
            .submenu("~О~кно", Menu::new().item("~М~озаика", cm::TILE).submenu("~Е~щё", Menu::new().item("~К~аскад", cm::CASCADE)))
    }

    fn status() -> Vec<StatusDef> {
        vec![StatusDef::all(vec![
            StatusItem::new("~Ctrl+P~ Команды", kb::ctrl('P'), cm::COMMAND_PALETTE),
            StatusItem::new("~F10~ Меню", kb::F10, cm::MENU),
            StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
            StatusItem::new("~F5~", kb::F5, cm::ZOOM),
        ])]
    }

    #[test]
    fn fuzzy_basics() {
        assert_eq!(fuzzy_match("", "что угодно").unwrap().score, 0);
        assert!(fuzzy_match("сохр", "Открыть").is_none());
        // Начало слова лучше середины.
        let a = fuzzy_match("ок", "Открыть окно").unwrap();
        assert_eq!(a.positions, vec![8, 9]);
        // Регистр не важен, пробелы в запросе пропускаются.
        assert!(fuzzy_match("СОХР КАК", "сохранить как").is_some());
        // Другая раскладка — только через палитру (`match_any_layout`).
        assert!(fuzzy_match("ыфму", "Save").is_none());
        assert!(match_any_layout("ыфму", "Save").is_some());
        assert!(match_any_layout("cj[h", "Сохранить").is_some());
    }

    #[test]
    fn collects_from_menu_and_status() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), Some(menu()), Some(status()));
        app.disable_command(cm::CASCADE);
        let cmds = CommandPalette::collect(&app);
        let labels: Vec<String> = cmds.iter().map(|c| c.label()).collect();
        assert_eq!(
            labels,
            vec!["Файл › Открыть…", "Файл › Сохранить", "Файл › Сохранить как…", "Файл › Сохранить всё", "Файл › Выход", "Окно › Мозаика", "Меню"]
        );
        // Клавиша — из пункта меню; у «Меню» — из строки состояния.
        assert_eq!(cmds[1].key, "F2");
        assert_eq!(cmds.last().unwrap().key, "F10");
    }

    #[test]
    fn filters_and_ranks() {
        let cmds = commands_from_menu(&menu());
        let mut p = CommandPalette::new(Rect::new(0, 0, 50, 10), cmds);
        p.set_query("сохр");
        assert_eq!(p.shown_labels()[..3], ["Файл › Сохранить", "Файл › Сохранить как…", "Файл › Сохранить всё"]);
        p.set_query("схк");
        assert_eq!(p.selected().unwrap().command, cm::SAVE_AS);
        p.set_query("мзк");
        assert_eq!(p.selected().unwrap().command, cm::TILE);
        p.set_query("каскад");
        assert_eq!(p.selected().unwrap().label(), "Окно › Ещё › Каскад");
        p.set_query("ъъъ");
        assert_eq!(p.shown_count(), 0);
        assert!(p.selected().is_none());
    }

    #[test]
    fn command_palette_command_runs_choice() {
        // Ctrl+P (из строки состояния) → набрать «всё» → Enter.
        let mut b = HeadlessBackend::new(80, 25);
        b.push_key(kb::ctrl('P'));
        for c in "всё".chars() {
            b.push_key(KeyEvent::new(Key::Char(c), Mods::NONE));
        }
        b.push_key(kb::ENTER);
        let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
        /// Запоминает пришедшие обработчику команды.
        struct Rec(Vec<u16>);
        impl crate::AppHandler for Rec {
            fn handle_event(&mut self, _: &mut Program, ev: &mut Event) {
                if let Some(c) = ev.command() {
                    self.0.push(c);
                }
            }
        }
        let mut rec = Rec(Vec::new());
        app.pump(&mut rec);
        assert!(rec.0.contains(&CM_SAVE_ALL), "{:?}", rec.0);
        // Теперь «Сохранить всё» — первая среди недавних.
        let mut p = CommandPalette::new(Rect::new(0, 0, 50, 10), CommandPalette::collect(&app));
        p.set_query("");
        assert_eq!(p.selected().unwrap().command, CM_SAVE_ALL);
    }

    #[test]
    fn draws_query_count_and_highlight() {
        let cmds = commands_from_menu(&menu());
        let mut app = Program::new(Box::new(HeadlessBackend::new(60, 16)), None, None);
        let mut d = Dialog::new(Rect::new(0, 0, 50, 10), "К");
        let mut p = CommandPalette::new(Rect::new(1, 1, 49, 9), cmds);
        p.set_query("сохр");
        d.add(p);
        app.insert_window(d);
        app.redraw();
        let s = app.screen_text();
        println!("{s}");
        assert!(s.contains("› сохр"), "{s}");
        assert!(s.contains(" 3 / 7 "), "{s}");
        assert!(s.contains("Файл › Сохранить") && s.contains("F2"), "{s}");
    }
}
