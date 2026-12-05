//! Панель `FilePanel`: вкладки, история, выделение, сортировка, чтение
//! каталогов и все методы, которые вызывает программа.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::event::{cm, Event, Info};
use crate::geometry::Rect;
use crate::text::{fit_width, str_width};
use crate::view::{of, Ctx, DrawCtx, ViewState};
use crate::widgets::Align;

use super::colors::FilePanelColors;
use super::entry::{PanelEntry, SortMode};
use super::filter::{glob_match, FileFilter};

// ----------------------------------------------------------------------

/// Виртуальная панель (результаты поиска).
#[derive(Clone, Debug)]
pub(super) struct Listing {
    pub(super) title: String,
    base: PathBuf,
    items: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub(super) struct Tab {
    pub(super) path: PathBuf,
    pub(super) entries: Vec<PanelEntry>,
    /// Видимые записи (индексы в `entries`) в порядке показа.
    pub(super) view: Vec<usize>,
    pub(super) cursor: usize,
    pub(super) top: usize,
    /// Выделенные (по полному пути).
    pub(super) marked: BTreeSet<PathBuf>,
    filter: FileFilter,
    history: Vec<PathBuf>,
    pub(super) listing: Option<Listing>,
    pub(super) dir_sizes: HashMap<PathBuf, u64>,
    pub(super) error: Option<String>,
}

impl Tab {
    fn new(path: PathBuf) -> Tab {
        Tab {
            path,
            entries: Vec::new(),
            view: Vec::new(),
            cursor: 0,
            top: 0,
            marked: BTreeSet::new(),
            filter: FileFilter::default(),
            history: Vec::new(),
            listing: None,
            dir_sizes: HashMap::new(),
            error: None,
        }
    }
}

/// Сколько каталогов помнить в истории вкладки.
pub const HISTORY_LIMIT: usize = 50;

// ----------------------------------------------------------------------
// Панель
// ----------------------------------------------------------------------

/// Файловая панель.
pub struct FilePanel {
    pub vs: ViewState,
    pub(super) tabs: Vec<Tab>,
    pub(super) active: usize,
    /// Порядок файлов (для всех вкладок).
    pub sort: SortMode,
    pub sort_reverse: bool,
    /// Каталоги вперемешку с файлами (иначе — сверху).
    pub sort_mix_dirs: bool,
    /// Различать регистр при сортировке по имени.
    pub sort_case_sensitive: bool,
    /// Показывать скрытые файлы.
    pub show_hidden: bool,
    /// Свои цвета (иначе — по палитре владельца).
    pub colors: Option<FilePanelColors>,
    /// Быстрый поиск: набранный текст.
    pub(super) quick: Option<String>,
    /// Путь, о котором последний раз сообщали владельцу.
    last_announced: PathBuf,
}

impl FilePanel {
    /// Панель с каталогом `path` (если его нельзя прочитать — текущий каталог).
    pub fn new(bounds: Rect, path: &Path) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let mut p = FilePanel {
            vs,
            tabs: vec![Tab::new(PathBuf::new())],
            active: 0,
            sort: SortMode::Name,
            sort_reverse: false,
            sort_mix_dirs: false,
            sort_case_sensitive: false,
            show_hidden: true,
            colors: None,
            quick: None,
            last_announced: PathBuf::new(),
        };
        if p.set_path(path).is_err() {
            let cur = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
            let _ = p.set_path(&cur);
        }
        p.last_announced = p.path().to_path_buf();
        p
    }

    pub(super) fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    // --- каталог ---

    /// Текущий каталог вкладки (у виртуальной панели — её корень).
    pub fn path(&self) -> &Path {
        &self.tab().path
    }

    /// Перейти в каталог. Курсор — на первую запись.
    pub fn set_path(&mut self, path: &Path) -> Result<(), String> {
        self.change_dir(path, None)
    }

    /// Перейти в каталог и поставить курсор на файл `select` (если есть).
    pub fn change_dir(&mut self, path: &Path, select: Option<&str>) -> Result<(), String> {
        let abs = crate::widgets::filedlg::normalize(&crate::widgets::editor::absolute(path));
        let entries = read_entries(&abs).map_err(|e| format!("{}: {}", abs.display(), e))?;
        let t = self.tab_mut();
        if t.path != abs && !t.path.as_os_str().is_empty() && t.listing.is_none() {
            let old = t.path.clone();
            t.history.retain(|p| p != &old);
            t.history.push(old);
            if t.history.len() > HISTORY_LIMIT {
                t.history.remove(0);
            }
        }
        t.path = abs;
        t.entries = entries;
        t.listing = None;
        t.marked.clear();
        t.dir_sizes.clear();
        t.error = None;
        t.cursor = 0;
        t.top = 0;
        self.rebuild_view();
        if let Some(name) = select {
            self.select_name(name);
        }
        Ok(())
    }

    /// Перечитать каталог, сохранив курсор и выделение.
    pub fn refresh(&mut self) {
        let cur = self.current().map(|e| e.path.clone());
        let t = self.tab_mut();
        let path = t.path.clone();
        if let Some(l) = t.listing.clone() {
            t.entries = listing_entries(&l);
        } else {
            // Каталог могли удалить — поднимаемся до существующего.
            let mut p = path.clone();
            while !p.is_dir() {
                match p.parent() {
                    Some(q) => p = q.to_path_buf(),
                    None => break,
                }
            }
            match read_entries(&p) {
                Ok(e) => {
                    t.entries = e;
                    t.path = p;
                    t.error = None;
                }
                Err(e) => t.error = Some(e.to_string()),
            }
        }
        let names: BTreeSet<PathBuf> = t.entries.iter().map(|e| e.path.clone()).collect();
        t.marked.retain(|m| names.contains(m));
        self.rebuild_view();
        if let Some(c) = cur {
            if !self.select_path(&c) {
                self.clamp_cursor();
            }
        }
    }

    /// Наверх: из виртуальной панели — в её корень, иначе — в родительский
    /// каталог (курсор — на каталог, из которого вышли).
    pub fn go_up(&mut self) -> bool {
        if self.tab().listing.is_some() {
            let base = self.path().to_path_buf();
            return self.change_dir(&base, None).is_ok();
        }
        let path = self.path().to_path_buf();
        match path.parent() {
            Some(parent) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                self.change_dir(parent, name.as_deref()).is_ok()
            }
            None => false,
        }
    }

    /// Войти в каталог под курсором. `false` — под курсором не каталог.
    pub fn enter(&mut self) -> bool {
        let e = match self.current() {
            Some(e) => e.clone(),
            None => return false,
        };
        if e.is_parent() {
            return self.go_up();
        }
        if !e.is_dir() {
            return false;
        }
        if let Err(msg) = self.change_dir(&e.path, None) {
            self.tab_mut().error = Some(msg);
        }
        true
    }

    /// Ошибка последнего чтения каталога (показывается в строке сведений).
    pub fn error(&self) -> Option<&str> {
        self.tab().error.as_deref()
    }

    /// Показать сообщение в строке сведений (до следующего перехода).
    pub fn set_message(&mut self, msg: &str) {
        self.tab_mut().error = Some(msg.to_string());
    }

    /// История каталогов вкладки (старые — первыми).
    pub fn history(&self) -> &[PathBuf] {
        &self.tab().history
    }

    // --- записи и курсор ---

    /// Видимые записи в порядке показа.
    pub fn entries(&self) -> Vec<&PanelEntry> {
        let t = self.tab();
        t.view.iter().map(|&i| &t.entries[i]).collect()
    }

    /// Запись под курсором.
    pub fn current(&self) -> Option<&PanelEntry> {
        let t = self.tab();
        t.view.get(t.cursor).map(|&i| &t.entries[i])
    }

    /// Номер курсора среди видимых записей.
    pub fn cursor(&self) -> usize {
        self.tab().cursor
    }

    pub fn set_cursor(&mut self, i: usize) {
        self.tab_mut().cursor = i;
        self.clamp_cursor();
    }

    /// Поставить курсор на запись с таким показываемым именем.
    pub fn select_name(&mut self, name: &str) -> bool {
        let t = self.tab();
        match t.view.iter().position(|&i| t.entries[i].name == name) {
            Some(p) => {
                self.set_cursor(p);
                true
            }
            None => false,
        }
    }

    /// Поставить курсор на запись с таким путём.
    pub fn select_path(&mut self, path: &Path) -> bool {
        let t = self.tab();
        match t.view.iter().position(|&i| t.entries[i].path == path) {
            Some(p) => {
                self.set_cursor(p);
                true
            }
            None => false,
        }
    }

    // --- выделение ---

    /// Выделенные записи (в порядке показа).
    pub fn marked(&self) -> Vec<&PanelEntry> {
        let t = self.tab();
        t.view.iter().map(|&i| &t.entries[i]).filter(|e| t.marked.contains(&e.path)).collect()
    }

    /// Пути для операции: выделенные, а если выделения нет — файл под
    /// курсором (кроме `..`).
    pub fn targets(&self) -> Vec<PathBuf> {
        let m = self.marked();
        if !m.is_empty() {
            return m.iter().map(|e| e.path.clone()).collect();
        }
        match self.current() {
            Some(e) if !e.is_parent() => vec![e.path.clone()],
            _ => Vec::new(),
        }
    }

    /// Переключить выделение файла под курсором.
    pub fn toggle_mark(&mut self) {
        if let Some(e) = self.current().cloned() {
            if e.is_parent() {
                return;
            }
            let t = self.tab_mut();
            if !t.marked.remove(&e.path) {
                t.marked.insert(e.path);
            }
        }
    }

    /// Выделить (`on`) или снять выделение с файлов по шаблону. Каталоги —
    /// только если шаблон явно на них подходит. Возвращает число изменённых.
    pub fn mark_glob(&mut self, pattern: &str, on: bool) -> usize {
        let cs = !cfg!(windows);
        let t = self.tab_mut();
        let mut n = 0;
        for &i in &t.view {
            let e = &t.entries[i];
            if e.is_parent() || !pattern.split(',').map(|p| p.trim()).any(|p| !p.is_empty() && glob_match(p, &e.name, cs)) {
                continue;
            }
            let changed = if on { t.marked.insert(e.path.clone()) } else { t.marked.remove(&e.path) };
            if changed {
                n += 1;
            }
        }
        n
    }

    /// Инвертировать выделение файлов (каталоги не трогаются).
    pub fn invert_marks(&mut self) {
        let t = self.tab_mut();
        for &i in &t.view {
            let e = &t.entries[i];
            if e.is_dir() {
                continue;
            }
            if !t.marked.remove(&e.path) {
                t.marked.insert(e.path.clone());
            }
        }
    }

    pub fn clear_marks(&mut self) {
        self.tab_mut().marked.clear();
    }

    // --- фильтр, скрытые, сортировка ---

    /// Фильтр вкладки (строка).
    pub fn filter(&self) -> &str {
        self.tab().filter.text()
    }

    /// Задать фильтр вкладки (`""` — без фильтра).
    pub fn set_filter(&mut self, text: &str) {
        let cur = self.current().map(|e| e.path.clone());
        self.tab_mut().filter = FileFilter::parse(text);
        self.rebuild_view();
        if let Some(c) = cur {
            self.select_path(&c);
        }
    }

    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.resort();
    }

    /// Задать порядок и перестроить все вкладки.
    pub fn set_sort(&mut self, mode: SortMode, reverse: bool) {
        self.sort = mode;
        self.sort_reverse = reverse;
        self.resort();
    }

    /// Перестроить список после изменения настроек сортировки/показа.
    pub fn resort(&mut self) {
        let keep = self.active;
        for i in 0..self.tabs.len() {
            self.active = i;
            let cur = self.current().map(|e| e.path.clone());
            self.rebuild_view();
            if let Some(c) = cur {
                self.select_path(&c);
            }
        }
        self.active = keep;
    }

    // --- вкладки ---

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_tab(&self) -> usize {
        self.active
    }

    /// Новая вкладка с тем же каталогом (становится активной).
    pub fn new_tab(&mut self) {
        let mut t = self.tab().clone();
        t.marked.clear();
        t.history.clear();
        self.tabs.insert(self.active + 1, t);
        self.active += 1;
    }

    /// Закрыть вкладку (последнюю закрыть нельзя).
    pub fn close_tab(&mut self) -> bool {
        if self.tabs.len() <= 1 {
            return false;
        }
        self.tabs.remove(self.active);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }

    pub fn select_tab(&mut self, i: usize) {
        if i < self.tabs.len() {
            self.active = i;
            self.quick = None;
        }
    }

    pub fn next_tab(&mut self) {
        self.select_tab((self.active + 1) % self.tabs.len());
    }

    pub fn prev_tab(&mut self) {
        self.select_tab((self.active + self.tabs.len() - 1) % self.tabs.len());
    }

    /// Каталоги всех вкладок.
    pub fn tab_paths(&self) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.path.clone()).collect()
    }

    // --- виртуальная панель, размеры ---

    /// Показать список путей как «виртуальную панель» (panelize в lfm):
    /// имена — пути относительно `base`, `..` возвращает в `base`.
    pub fn set_listing(&mut self, title: &str, base: &Path, items: Vec<PathBuf>) {
        let l = Listing { title: title.to_string(), base: base.to_path_buf(), items };
        let t = self.tab_mut();
        t.entries = listing_entries(&l);
        t.path = l.base.clone();
        t.listing = Some(l);
        t.marked.clear();
        t.dir_sizes.clear();
        t.error = None;
        t.cursor = 0;
        t.top = 0;
        self.rebuild_view();
    }

    /// Виртуальная панель ли сейчас (и её заголовок).
    pub fn listing_title(&self) -> Option<&str> {
        self.tab().listing.as_ref().map(|l| l.title.as_str())
    }

    /// Посчитать размеры каталогов: выделенных, а если выделения нет —
    /// всех. Размеры показываются в столбце «Размер». Возвращает сумму.
    pub fn calc_dir_sizes(&mut self) -> u64 {
        let marked: Vec<PathBuf> = self.marked().iter().filter(|e| e.is_dir()).map(|e| e.path.clone()).collect();
        let dirs: Vec<PathBuf> =
            if marked.is_empty() { self.entries().iter().filter(|e| e.is_dir() && !e.is_parent()).map(|e| e.path.clone()).collect() } else { marked };
        let mut total = 0;
        for d in dirs {
            let (b, _) = crate::fileops::dir_size(&d);
            total += b;
            self.tab_mut().dir_sizes.insert(d, b);
        }
        total
    }

    /// Посчитанный размер каталога (если считали).
    pub fn dir_size(&self, path: &Path) -> Option<u64> {
        self.tab().dir_sizes.get(path).copied()
    }

    // --- внутреннее ---

    fn rebuild_view(&mut self) {
        let (sort, rev, mix, cs, hidden) = (self.sort, self.sort_reverse, self.sort_mix_dirs, self.sort_case_sensitive, self.show_hidden);
        let t = &mut self.tabs[self.active];
        let mut view: Vec<usize> = (0..t.entries.len())
            .filter(|&i| {
                let e = &t.entries[i];
                e.is_parent() || ((hidden || !e.hidden) && (e.is_dir() || !t.filter.hides(&e.name)))
            })
            .collect();
        let entries = &t.entries;
        let dir_rank = |e: &PanelEntry| {
            if e.is_parent() {
                0
            } else if !mix && e.is_dir() {
                1
            } else {
                2
            }
        };
        let name_key = |e: &PanelEntry| {
            if cs {
                e.name.clone()
            } else {
                e.name.to_lowercase()
            }
        };
        view.sort_by(|&a, &b| {
            let (x, y) = (&entries[a], &entries[b]);
            let r = dir_rank(x).cmp(&dir_rank(y));
            if r != std::cmp::Ordering::Equal || x.is_parent() {
                return r;
            }
            let o = match sort {
                SortMode::Name => name_key(x).cmp(&name_key(y)),
                SortMode::Ext => x.extension().cmp(&y.extension()).then_with(|| name_key(x).cmp(&name_key(y))),
                SortMode::Size => x.size.cmp(&y.size).then_with(|| name_key(x).cmp(&name_key(y))),
                SortMode::Time => x.modified.cmp(&y.modified).then_with(|| name_key(x).cmp(&name_key(y))),
                SortMode::Unsorted => a.cmp(&b),
            };
            if rev {
                o.reverse()
            } else {
                o
            }
        });
        t.view = view;
        self.clamp_cursor();
    }

    pub(super) fn clamp_cursor(&mut self) {
        let rows = self.rows().max(1);
        let t = self.tab_mut();
        let n = t.view.len();
        if n == 0 {
            t.cursor = 0;
            t.top = 0;
            return;
        }
        t.cursor = t.cursor.min(n - 1);
        if t.cursor < t.top {
            t.top = t.cursor;
        } else if t.cursor >= t.top + rows {
            t.top = t.cursor + 1 - rows;
        }
        t.top = t.top.min(n.saturating_sub(rows));
    }

    /// Строк под список файлов: рамка, заголовки, разделитель, сведения.
    pub(super) fn rows(&self) -> usize {
        (self.vs.size.y - 5).max(1) as usize
    }

    pub(super) fn move_cursor(&mut self, delta: i64) {
        let n = self.tab().view.len() as i64;
        if n == 0 {
            return;
        }
        let c = (self.tab().cursor as i64 + delta).clamp(0, n - 1);
        self.set_cursor(c as usize);
    }

    /// Быстрый поиск: к первой записи, начинающейся с текста (без учёта
    /// регистра), иначе — содержащей его. `false` — не нашлось.
    pub fn quick_find(&mut self, text: &str) -> bool {
        let q = text.to_lowercase();
        let t = self.tab();
        let names: Vec<String> = t.view.iter().map(|&i| t.entries[i].name.to_lowercase()).collect();
        let pos = names.iter().position(|n| n.starts_with(&q)).or_else(|| names.iter().position(|n| n.contains(&q)));
        match pos {
            Some(p) => {
                self.set_cursor(p);
                true
            }
            None => false,
        }
    }

    /// Ширины столбцов: (имя, размер, дата) — 0, если столбца нет.
    pub(super) fn columns(&self) -> (usize, usize, usize) {
        let w = (self.vs.size.x - 2).max(1) as usize;
        if w >= 46 {
            (w - 1 - 8 - 1 - 14, 8, 14)
        } else if w >= 22 {
            (w - 1 - 8, 8, 0)
        } else {
            (w, 0, 0)
        }
    }

    /// Участки вкладок в верхней рамке: (x начала, x конца, текст).
    pub(super) fn tab_spans(&self) -> Vec<(i32, i32, String)> {
        let w = self.vs.size.x;
        let mut out = Vec::new();
        if self.tabs.len() == 1 {
            return out;
        }
        let mut x = 1;
        let each = ((w - 2 - 8) / self.tabs.len() as i32).max(5) as usize;
        for (i, t) in self.tabs.iter().enumerate() {
            let name = match &t.listing {
                Some(l) => l.title.clone(),
                None => t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| t.path.display().to_string()),
            };
            let label = format!(" {}:{} ", i + 1, name);
            let label = if str_width(&label) > each { format!("{} ", fit_width(&label, each - 1, Align::Left).trim_end()) } else { label };
            let lw = str_width(&label) as i32;
            if x + lw > w - 1 {
                break;
            }
            out.push((x, x + lw, label));
            x += lw;
        }
        out
    }

    pub(super) fn colors(&self, dc: &DrawCtx) -> FilePanelColors {
        if let Some(c) = self.colors {
            return c;
        }
        let (fp, fa, n, c) = match dc.owner_palette_len() {
            8 => (1, 2, 6, 7),
            32 => (1, 2, 26, 27),
            l if l >= 100 => (8, 9, 13, 14),
            _ => return FilePanelColors::derive(0x17, 0x1F, 0x1B, 0x30),
        };
        FilePanelColors::derive(dc.color(fp), dc.color(fa), dc.color(n), dc.color(c))
    }

    pub(super) fn flags(&self) -> String {
        let mut s = String::from("[");
        let l = self.sort.letter();
        s.push(if self.sort_reverse { l.to_ascii_uppercase() } else { l });
        if self.show_hidden {
            s.push('.');
        }
        if !self.tab().filter.is_empty() {
            s.push('f');
        }
        if self.tab().listing.is_some() {
            s.push('p');
        }
        s.push(']');
        s
    }

    pub(super) fn post_dir_changed(&mut self, ctx: &mut Ctx) {
        if self.last_announced != self.path() {
            self.last_announced = self.path().to_path_buf();
            ctx.message(cm::FILE_PANEL_DIR_CHANGED, Info::Id(self.vs.id));
        }
    }

    /// Enter: в каталог или команда «выполнить файл».
    pub(super) fn activate(&mut self, ctx: &mut Ctx) {
        if !self.enter() && self.current().is_some() {
            ctx.put_event(Event::command_event(cm::FILE_PANEL_EXECUTE));
        }
    }
}

/// Прочитать каталог: `..` (если есть родитель) и записи.
fn read_entries(path: &Path) -> std::io::Result<Vec<PanelEntry>> {
    let rd = fs::read_dir(path)?;
    let mut v = Vec::new();
    if path.parent().is_some() {
        v.push(PanelEntry::parent(path.parent().unwrap()));
    }
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        v.push(PanelEntry::from_path(&e.path(), &name));
    }
    Ok(v)
}

fn listing_entries(l: &Listing) -> Vec<PanelEntry> {
    let mut v = vec![PanelEntry::parent(&l.base)];
    for p in &l.items {
        let name = p.strip_prefix(&l.base).unwrap_or(p).to_string_lossy().into_owned();
        v.push(PanelEntry::from_path(p, &name));
    }
    v
}
