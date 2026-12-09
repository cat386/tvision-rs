//! Структура `TreeView`: настройка, доступ к узлам, курсор, раскрытие,
//! флажки и правка дерева — всё, что вызывает программа.

use std::time::Duration;

use crate::event::cm;
use crate::geometry::Rect;
use crate::view::{gf, of, ViewId, ViewState};
use crate::widgets::typeahead::TypeAhead;

use super::node::{CheckState, TreeLoader, TreeNode, TreePath};
use super::style::{TreeColors, TreeGlyphs};

/// Сколько ждать следующей буквы быстрого поиска, прежде чем начать заново.
pub(super) const SEARCH_TIMEOUT: Duration = Duration::from_millis(1200);

/// Видимая строка дерева. Путь и направляющие лежат в общих буферах
/// `TreeView::row_paths` и `TreeView::row_guides`, чтобы перестройка
/// списка строк не выделяла два `Vec` на каждую строку.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Row {
    /// Начало пути в `row_paths`; длина пути — `depth`.
    pub(super) at: usize,
    /// Начало направляющих в `row_guides`; их `depth - 1`:
    /// `guides[l]` — рисовать вертикаль на уровне `l` (предок не последний).
    pub(super) guides_at: usize,
    pub(super) depth: usize,
    pub(super) last: bool,
}

impl Row {
    pub(super) fn level(&self) -> usize {
        self.depth - 1
    }
}

// ======================================================================
// Представление
// ======================================================================

/// Дерево с прокруткой, ленивой загрузкой и флажками.
pub struct TreeView {
    pub vs: ViewState,
    pub(super) roots: Vec<TreeNode>,
    pub v_scroll: Option<ViewId>,
    pub h_scroll: Option<ViewId>,

    // --- настройки ---
    /// Рисовать линии ветвей (иначе — только отступы).
    pub show_lines: bool,
    /// Флажки перед текстом.
    pub checkboxes: bool,
    /// Enter и двойной щелчок по узлу с детьми раскрывают/сворачивают его,
    /// а `cm::LIST_ITEM_SELECTED` посылается только для листьев. Если
    /// `false` — сообщение посылается всегда, раскрытие — стрелками, `+`/`-`.
    pub enter_toggles: bool,
    pub glyphs: TreeGlyphs,
    /// Свои цвета (`None` — по палитре владельца).
    pub colors: Option<TreeColors>,
    loader: Option<TreeLoader>,

    // --- состояние ---
    pub(super) rows: Vec<Row>,
    /// Пути всех видимых строк подряд (см. `Row::at`).
    pub(super) row_paths: Vec<usize>,
    /// Направляющие всех видимых строк подряд (см. `Row::guides_at`).
    pub(super) row_guides: Vec<bool>,
    pub(super) cursor: usize,
    pub(super) top: usize,
    /// Горизонтальный сдвиг в ячейках.
    pub(super) left: usize,
    /// Ширина самой длинной строки.
    pub(super) max_width: usize,
    /// Быстрый поиск по буквам (с таймаутом).
    pub(super) search: TypeAhead,
    /// Сообщения, накопленные методами без `Ctx` (раскрытие, флажки).
    pub(super) pending: Vec<u16>,
    pub(super) last_sent: Option<(usize, usize, usize, usize, i32, i32)>,
    pub(super) last_cursor: Option<TreePath>,
}

impl TreeView {
    /// Дерево из узлов верхнего уровня. `v_scroll`, `h_scroll` — id полос
    /// прокрутки в той же группе (или `None`).
    pub fn new(bounds: Rect, roots: Vec<TreeNode>, v_scroll: Option<ViewId>, h_scroll: Option<ViewId>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let mut t = TreeView {
            vs,
            roots,
            v_scroll,
            h_scroll,
            show_lines: true,
            checkboxes: false,
            enter_toggles: true,
            glyphs: TreeGlyphs::UNICODE,
            colors: None,
            loader: None,
            rows: Vec::new(),
            row_paths: Vec::new(),
            row_guides: Vec::new(),
            cursor: 0,
            top: 0,
            left: 0,
            max_width: 0,
            search: TypeAhead::new(Some(SEARCH_TIMEOUT)),
            pending: Vec::new(),
            last_sent: None,
            last_cursor: None,
        };
        t.rebuild();
        t
    }

    // --- настройка цепочкой вызовов ---

    pub fn lines(mut self, on: bool) -> Self {
        self.show_lines = on;
        self.rebuild();
        self
    }

    pub fn checkboxes(mut self, on: bool) -> Self {
        self.checkboxes = on;
        self.rebuild();
        self
    }

    pub fn enter_toggles(mut self, on: bool) -> Self {
        self.enter_toggles = on;
        self
    }

    pub fn glyphs(mut self, g: TreeGlyphs) -> Self {
        self.glyphs = g;
        self
    }

    pub fn with_colors(mut self, c: TreeColors) -> Self {
        self.colors = Some(c);
        self
    }

    /// Функция ленивой загрузки детей (для узлов с `lazy = true`).
    pub fn with_loader(mut self, f: impl FnMut(&[usize], &TreeNode) -> Vec<TreeNode> + 'static) -> Self {
        self.loader = Some(Box::new(f));
        self
    }

    // ------------------------------------------------------------------
    // Доступ к узлам
    // ------------------------------------------------------------------

    /// Узлы верхнего уровня.
    pub fn roots(&self) -> &[TreeNode] {
        &self.roots
    }

    /// Узлы для правки «на месте». После изменений вызовите [`refresh`](Self::refresh).
    pub fn roots_mut(&mut self) -> &mut Vec<TreeNode> {
        &mut self.roots
    }

    /// Заменить всё дерево (курсор — на первый узел).
    pub fn set_roots(&mut self, roots: Vec<TreeNode>) {
        self.roots = roots;
        self.cursor = 0;
        self.top = 0;
        self.left = 0;
        self.rebuild();
    }

    /// Узел по пути.
    pub fn node(&self, path: &[usize]) -> Option<&TreeNode> {
        let (first, rest) = path.split_first()?;
        let mut n = self.roots.get(*first)?;
        for &i in rest {
            n = n.children.get(i)?;
        }
        Some(n)
    }

    /// Узел по пути для правки. После изменений вызовите [`refresh`](Self::refresh).
    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut TreeNode> {
        let (first, rest) = path.split_first()?;
        let mut n = self.roots.get_mut(*first)?;
        for &i in rest {
            n = n.children.get_mut(i)?;
        }
        Some(n)
    }

    /// Тексты узлов от корня до `path`: `["src", "widgets", "tree.rs"]`.
    pub fn path_texts(&self, path: &[usize]) -> Vec<String> {
        (1..=path.len()).filter_map(|n| self.node(&path[..n]).map(|x| x.text.clone())).collect()
    }

    /// Первый узел (обход в глубину по загруженным узлам, включая свёрнутые),
    /// для которого `pred` истинно.
    pub fn find(&self, pred: impl Fn(&TreeNode) -> bool) -> Option<TreePath> {
        fn rec(nodes: &[TreeNode], prefix: &mut TreePath, pred: &dyn Fn(&TreeNode) -> bool) -> Option<TreePath> {
            for (i, n) in nodes.iter().enumerate() {
                prefix.push(i);
                if pred(n) {
                    return Some(prefix.clone());
                }
                if let Some(p) = rec(&n.children, prefix, pred) {
                    return Some(p);
                }
                prefix.pop();
            }
            None
        }
        rec(&self.roots, &mut Vec::new(), &pred)
    }

    /// Найти узел по точному тексту.
    pub fn find_text(&self, text: &str) -> Option<TreePath> {
        self.find(|n| n.text == text)
    }

    /// Обойти все загруженные узлы: `f(путь, узел)`.
    pub fn for_each(&self, mut f: impl FnMut(&[usize], &TreeNode)) {
        fn rec(nodes: &[TreeNode], prefix: &mut TreePath, f: &mut dyn FnMut(&[usize], &TreeNode)) {
            for (i, n) in nodes.iter().enumerate() {
                prefix.push(i);
                f(prefix, n);
                rec(&n.children, prefix, f);
                prefix.pop();
            }
        }
        rec(&self.roots, &mut Vec::new(), &mut f);
    }

    // ------------------------------------------------------------------
    // Курсор
    // ------------------------------------------------------------------

    /// Число видимых строк.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Путь узла в видимой строке `i`.
    pub fn row_path(&self, i: usize) -> Option<&[usize]> {
        self.rows.get(i).map(|r| self.path_of(r))
    }

    /// Номер строки с курсором.
    pub fn cursor_row(&self) -> usize {
        self.cursor
    }

    /// Путь узла под курсором.
    pub fn cursor_path(&self) -> Option<TreePath> {
        self.rows.get(self.cursor).map(|r| self.path_of(r).to_vec())
    }

    /// Узел под курсором.
    pub fn current(&self) -> Option<&TreeNode> {
        self.rows.get(self.cursor).and_then(|r| self.node(self.path_of(r)))
    }

    /// Поставить курсор на строку `i`.
    pub fn set_cursor_row(&mut self, i: usize) {
        self.cursor = i.min(self.rows.len().saturating_sub(1));
        self.ensure_visible();
    }

    /// Поставить курсор на узел, раскрыв (и при необходимости загрузив) всех
    /// его предков. `false` — такого узла нет.
    pub fn select_path(&mut self, path: &[usize]) -> bool {
        if path.is_empty() {
            return false;
        }
        for n in 1..path.len() {
            let p = path[..n].to_vec();
            if self.node(&p).is_none() {
                return false;
            }
            self.load_if_needed(&p);
            match self.node_mut(&p) {
                Some(x) if !x.expanded => {
                    x.expanded = true;
                    self.pending.push(cm::TREE_NODE_TOGGLED);
                }
                _ => {}
            }
        }
        if self.node(path).is_none() {
            self.rebuild();
            return false;
        }
        self.rebuild();
        match self.rows.iter().position(|r| self.path_of(r) == path) {
            Some(i) => {
                self.cursor = i;
                self.ensure_visible();
                true
            }
            None => false,
        }
    }

    // ------------------------------------------------------------------
    // Раскрытие
    // ------------------------------------------------------------------

    /// Загрузить детей ленивого узла (если ещё не загружены).
    fn load_if_needed(&mut self, path: &[usize]) {
        let lazy = matches!(self.node(path), Some(n) if n.lazy);
        if !lazy {
            return;
        }
        let kids = match (self.loader.take(), self.node(path)) {
            (Some(mut f), Some(n)) => {
                let k = f(path, n);
                self.loader = Some(f);
                k
            }
            (f, _) => {
                self.loader = f;
                Vec::new()
            }
        };
        if let Some(n) = self.node_mut(path) {
            n.lazy = false;
            // Новые дети наследуют отметку родителя.
            let on = n.checked;
            n.children = kids;
            if on {
                n.set_checked_deep(true);
            }
        }
    }

    /// Раскрыть или свернуть узел.
    pub fn set_expanded(&mut self, path: &[usize], on: bool) {
        if on {
            self.load_if_needed(path);
        }
        if let Some(n) = self.node_mut(path) {
            if n.expanded != on && n.has_children() {
                n.expanded = on;
                self.pending.push(cm::TREE_NODE_TOGGLED);
            }
        }
        self.rebuild();
    }

    pub fn expand(&mut self, path: &[usize]) {
        self.set_expanded(path, true);
    }

    pub fn collapse(&mut self, path: &[usize]) {
        self.set_expanded(path, false);
    }

    /// Раскрыть, если свёрнут, и наоборот.
    pub fn toggle(&mut self, path: &[usize]) {
        let on = self.node(path).map(|n| !n.expanded).unwrap_or(false);
        self.set_expanded(path, on);
    }

    /// Раскрыть узел и всех его потомков. Ленивые узлы загружаются — для
    /// дерева файловой системы это может быть долго, поэтому глубина
    /// ограничена `max_depth` уровнями.
    pub fn expand_subtree(&mut self, path: &[usize], max_depth: usize) {
        fn rec(t: &mut TreeView, p: &mut TreePath, depth: usize) {
            if depth == 0 {
                return;
            }
            t.load_if_needed(p);
            let n = match t.node_mut(p) {
                Some(n) => n,
                None => return,
            };
            if !n.children.is_empty() {
                n.expanded = true;
            }
            let count = n.children.len();
            for i in 0..count {
                p.push(i);
                rec(t, p, depth - 1);
                p.pop();
            }
        }
        rec(self, &mut path.to_vec(), max_depth);
        self.pending.push(cm::TREE_NODE_TOGGLED);
        self.rebuild();
    }

    /// Раскрыть всё загруженное дерево (ленивые узлы не загружаются).
    pub fn expand_all(&mut self) {
        fn rec(nodes: &mut [TreeNode]) {
            for n in nodes {
                if !n.children.is_empty() {
                    n.expanded = true;
                    rec(&mut n.children);
                }
            }
        }
        rec(&mut self.roots);
        self.pending.push(cm::TREE_NODE_TOGGLED);
        self.rebuild();
    }

    /// Свернуть всё дерево.
    pub fn collapse_all(&mut self) {
        fn rec(nodes: &mut [TreeNode]) {
            for n in nodes {
                n.expanded = false;
                rec(&mut n.children);
            }
        }
        rec(&mut self.roots);
        self.pending.push(cm::TREE_NODE_TOGGLED);
        self.rebuild();
    }

    // ------------------------------------------------------------------
    // Флажки
    // ------------------------------------------------------------------

    /// Состояние флажка узла.
    pub fn check_state(&self, path: &[usize]) -> CheckState {
        self.node(path).map(|n| n.check_state()).unwrap_or(CheckState::Unchecked)
    }

    /// Отметить узел вместе со всем загруженным поддеревом.
    pub fn set_checked(&mut self, path: &[usize], on: bool) {
        if let Some(n) = self.node_mut(path) {
            n.set_checked_deep(on);
            self.pending.push(cm::TREE_CHECK_CHANGED);
        }
        self.sync_parent_checks();
    }

    /// Переключить флажок: частично отмеченный узел становится отмеченным.
    pub fn toggle_check(&mut self, path: &[usize]) {
        let on = self.check_state(path) != CheckState::Checked;
        self.set_checked(path, on);
    }

    /// Пути отмеченных листьев (узлов без загруженных детей) — то, что
    /// обычно нужно программе: файлы для копирования, выбранные компоненты.
    pub fn checked_paths(&self) -> Vec<TreePath> {
        let mut out = Vec::new();
        self.for_each(|p, n| {
            if n.children.is_empty() && n.checked {
                out.push(p.to_vec());
            }
        });
        out
    }

    /// Поле `checked` у родителей приводится в соответствие с детьми, чтобы
    /// ленивые дети, загруженные позже, унаследовали правильную отметку.
    fn sync_parent_checks(&mut self) {
        fn rec(nodes: &mut [TreeNode]) {
            for n in nodes {
                if !n.children.is_empty() {
                    rec(&mut n.children);
                    n.checked = n.check_state() == CheckState::Checked;
                }
            }
        }
        rec(&mut self.roots);
    }

    // ------------------------------------------------------------------
    // Правка дерева
    // ------------------------------------------------------------------

    /// Вставить узел ребёнком `parent` (`None` — на верхний уровень) на место
    /// `index` (больше числа детей — в конец). Возвращает путь нового узла.
    pub fn insert(&mut self, parent: Option<&[usize]>, index: usize, node: TreeNode) -> Option<TreePath> {
        let cur = self.cursor_path();
        let list = match parent {
            None => &mut self.roots,
            Some(p) => &mut self.node_mut(p)?.children,
        };
        let i = index.min(list.len());
        list.insert(i, node);
        let mut path = parent.map(|p| p.to_vec()).unwrap_or_default();
        path.push(i);
        // Курсор остаётся на том же узле: сдвигаем его путь, если вставка была перед ним.
        let cur = cur.map(|mut c| {
            let d = path.len() - 1;
            if c.len() > d && c[..d] == path[..d] && c[d] >= i {
                c[d] += 1;
            }
            c
        });
        self.rebuild_keep(cur);
        Some(path)
    }

    /// Добавить узел последним ребёнком `parent` (`None` — на верхний уровень).
    pub fn push(&mut self, parent: Option<&[usize]>, node: TreeNode) -> Option<TreePath> {
        self.insert(parent, usize::MAX, node)
    }

    /// Удалить узел вместе с поддеревом. Курсор переходит на следующего брата,
    /// а если его нет — на предыдущего или на родителя.
    pub fn remove(&mut self, path: &[usize]) -> Option<TreeNode> {
        let (last, parent) = path.split_last()?;
        let cur = self.cursor_path();
        let list = if parent.is_empty() { &mut self.roots } else { &mut self.node_mut(parent)?.children };
        if *last >= list.len() {
            return None;
        }
        let removed = list.remove(*last);
        let left = list.len();
        let cur = cur.map(|mut c| {
            let d = parent.len();
            if c.len() > d && c[..d] == *parent {
                if c[d] == *last {
                    // Удалён узел курсора (или его предок).
                    c.truncate(d + 1);
                    if left == 0 {
                        c.truncate(d);
                    } else if c[d] >= left {
                        c[d] = left - 1;
                    }
                } else if c[d] > *last {
                    c[d] -= 1;
                }
            }
            c
        });
        self.rebuild_keep(cur);
        Some(removed)
    }

    /// Пересобрать видимые строки после правки узлов (курсор остаётся на
    /// том же пути, а если узел скрыт — встаёт на ближайшего видимого предка).
    pub fn refresh(&mut self) {
        self.sync_parent_checks();
        self.rebuild();
    }
}
