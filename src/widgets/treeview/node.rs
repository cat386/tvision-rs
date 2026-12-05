//! Узел дерева `TreeNode`, путь к узлу `TreePath`, загрузчик детей
//! `TreeLoader` и состояние флажка `CheckState`.

use crate::color::Attr;

/// Путь к узлу: индексы детей от корня.
pub type TreePath = Vec<usize>;

/// Функция ленивой загрузки: получает путь и сам узел, возвращает детей.
pub type TreeLoader = Box<dyn FnMut(&[usize], &TreeNode) -> Vec<TreeNode>>;

// ======================================================================
// Узел
// ======================================================================

/// Узел дерева.
///
/// ```
/// use tvision::TreeNode;
/// let n = TreeNode::new("src")
///     .icon('▣')
///     .expanded(true)
///     .child(TreeNode::new("main.rs").data("src/main.rs"))
///     .child(TreeNode::new("lib.rs"));
/// assert_eq!(n.children.len(), 2);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeNode {
    pub text: String,
    pub children: Vec<TreeNode>,
    /// Узел раскрыт (у листа не важно).
    pub expanded: bool,
    /// Дети ещё не загружены: узел показывается со стрелкой «▸», а при
    /// первом раскрытии дети берутся у загрузчика ([`TreeView::with_loader`](super::TreeView::with_loader)).
    pub lazy: bool,
    /// Отметка флажка. У узла с детьми показываемое состояние вычисляется
    /// по детям ([`CheckState`]).
    pub checked: bool,
    /// Значок перед текстом.
    pub icon: Option<char>,
    /// Свой цвет текста (кроме строки с курсором).
    pub color: Option<Attr>,
    /// Данные программы (путь файла, ключ записи…). Дерево их не трогает.
    pub data: String,
}

impl TreeNode {
    /// Узел с текстом (без детей).
    pub fn new(text: &str) -> Self {
        TreeNode { text: text.into(), ..Default::default() }
    }

    /// Добавить ребёнка.
    pub fn child(mut self, n: TreeNode) -> Self {
        self.children.push(n);
        self
    }

    /// Задать всех детей.
    pub fn children(mut self, c: Vec<TreeNode>) -> Self {
        self.children = c;
        self
    }

    pub fn expanded(mut self, on: bool) -> Self {
        self.expanded = on;
        self
    }

    /// Дети будут загружены при первом раскрытии.
    pub fn lazy(mut self) -> Self {
        self.lazy = true;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    pub fn icon(mut self, c: char) -> Self {
        self.icon = Some(c);
        self
    }

    pub fn color(mut self, a: Attr) -> Self {
        self.color = Some(a);
        self
    }

    pub fn data(mut self, d: &str) -> Self {
        self.data = d.into();
        self
    }

    /// Есть ли (или могут ли появиться) дети — показывать ли стрелку.
    pub fn has_children(&self) -> bool {
        !self.children.is_empty() || self.lazy
    }

    /// Состояние флажка с учётом детей.
    pub fn check_state(&self) -> CheckState {
        if self.children.is_empty() {
            return if self.checked { CheckState::Checked } else { CheckState::Unchecked };
        }
        let mut any_on = false;
        let mut any_off = false;
        for c in &self.children {
            match c.check_state() {
                CheckState::Checked => any_on = true,
                CheckState::Unchecked => any_off = true,
                CheckState::Partial => return CheckState::Partial,
            }
            if any_on && any_off {
                return CheckState::Partial;
            }
        }
        if any_on {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        }
    }

    /// Отметить узел и всё загруженное поддерево.
    pub fn set_checked_deep(&mut self, on: bool) {
        self.checked = on;
        for c in &mut self.children {
            c.set_checked_deep(on);
        }
    }

    /// Число узлов в поддереве (вместе с самим узлом, только загруженные).
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(|c| c.count()).sum::<usize>()
    }
}

/// Состояние флажка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Checked,
    /// Отмечена часть детей.
    Partial,
}
