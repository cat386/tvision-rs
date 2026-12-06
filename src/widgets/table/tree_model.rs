//! Узлы и плоское отображение раскрытых ветвей для TreeTable.

use std::cell::RefCell;
use std::rc::Rc;

use super::model::sort_indices;
use super::TableModel;
use crate::widgets::TreePath;

/// Узел дерева с несколькими текстовыми колонками.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeTableNode {
    pub cells: Vec<String>,
    pub children: Vec<TreeTableNode>,
    pub expanded: bool,
}

impl TreeTableNode {
    pub fn new(cells: &[&str]) -> Self {
        Self { cells: cells.iter().map(|s| s.to_string()).collect(), ..Self::default() }
    }

    pub fn child(mut self, node: Self) -> Self {
        self.children.push(node);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }
}

pub(super) struct TreeState {
    pub headers: Vec<String>,
    pub roots: Vec<TreeTableNode>,
    pub rows: Vec<TreePath>,
    pub sort: Option<(usize, bool)>,
    pub revision: u64,
}

impl TreeState {
    pub fn node(&self, path: &[usize]) -> Option<&TreeTableNode> {
        let mut nodes = &self.roots;
        let mut found = None;
        for &index in path {
            let node = nodes.get(index)?;
            found = Some(node);
            nodes = &node.children;
        }
        found
    }

    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut TreeTableNode> {
        let (&first, rest) = path.split_first()?;
        let mut node = self.roots.get_mut(first)?;
        for &index in rest {
            node = node.children.get_mut(index)?;
        }
        Some(node)
    }

    pub fn rebuild(&mut self) {
        fn visit(nodes: &[TreeTableNode], path: &mut TreePath, sort: Option<(usize, bool)>, rows: &mut Vec<TreePath>) {
            let mut indices: Vec<_> = (0..nodes.len()).collect();
            if let Some((col, ascending)) = sort {
                sort_indices(&mut indices, |row| nodes[row].cells.get(col).cloned().unwrap_or_default(), ascending);
            }
            for index in indices {
                path.push(index);
                rows.push(path.clone());
                if nodes[index].expanded {
                    visit(&nodes[index].children, path, sort, rows);
                }
                path.pop();
            }
        }
        self.rows.clear();
        visit(&self.roots, &mut Vec::new(), self.sort, &mut self.rows);
        self.revision = self.revision.wrapping_add(1);
    }
}

#[derive(Clone)]
pub(super) struct TreeRows(pub Rc<RefCell<TreeState>>);

impl TableModel for TreeRows {
    fn row_count(&self) -> usize {
        self.0.borrow().rows.len()
    }
    fn col_count(&self) -> usize {
        self.0.borrow().headers.len()
    }
    fn header(&self, col: usize) -> String {
        self.0.borrow().headers.get(col).cloned().unwrap_or_default()
    }

    fn cell(&self, row: usize, col: usize) -> String {
        let state = self.0.borrow();
        if col >= state.headers.len() {
            return String::new();
        }
        let Some(path) = state.rows.get(row) else { return String::new() };
        let Some(node) = state.node(path) else { return String::new() };
        let text = node.cells.get(col).cloned().unwrap_or_default();
        if col == 0 {
            let marker = if node.children.is_empty() {
                ' '
            } else if node.expanded {
                '▾'
            } else {
                '▸'
            };
            format!("{}{marker} {text}", "  ".repeat(path.len() - 1))
        } else {
            text
        }
    }

    fn editable(&self, row: usize, col: usize) -> bool {
        col > 0 && col < self.col_count() && row < self.row_count()
    }

    fn set_cell(&mut self, row: usize, col: usize, value: &str) -> bool {
        if !self.editable(row, col) {
            return false;
        }
        let mut state = self.0.borrow_mut();
        let path = state.rows[row].clone();
        let node = state.node_mut(&path).unwrap();
        node.cells.resize(node.cells.len().max(col + 1), String::new());
        node.cells[col] = value.to_owned();
        state.rebuild();
        true
    }

    fn sort(&mut self, col: usize, ascending: bool) -> bool {
        let mut state = self.0.borrow_mut();
        if col >= state.headers.len() {
            return false;
        }
        state.sort = Some((col, ascending));
        state.rebuild();
        true
    }
}
