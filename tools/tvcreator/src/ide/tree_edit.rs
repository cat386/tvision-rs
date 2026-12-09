//! Буфер поддеревьев и перенос в другую раскладку.
use super::*;

impl Ide {
    pub(super) fn copy_node(&mut self, app: &mut Program) {
        let path = match &self.sel {
            Sel::Form => &[][..],
            Sel::Node(path) => path,
        };
        self.node_clipboard = self.doc.node(path).cloned();
        app.notify(ToastLevel::Info, "Поддерево скопировано", "Вставка: Ctrl+Shift+V");
    }

    pub(super) fn paste_node(&mut self, app: &mut Program) {
        let Some(node) = self.node_clipboard.clone() else { return };
        let path = match &self.sel {
            Sel::Form => vec![],
            Sel::Node(path) => path.clone(),
        };
        let before = self.doc.clone();
        let result = self.doc.paste_subtree(&path, &node);
        self.finish_tree_edit(app, before, result);
    }

    pub(super) fn duplicate_node(&mut self, app: &mut Program) {
        let Sel::Node(path) = self.sel.clone() else { return };
        if path.is_empty() {
            return;
        }
        let Some(node) = self.doc.node(&path).cloned() else { return };
        let before = self.doc.clone();
        // Выделенная раскладка дублируется рядом, а не внутрь себя.
        let result = if node.is_layout() {
            let parent = &path[..path.len() - 1];
            let at = path[path.len() - 1] + 1;
            self.doc.paste_subtree(parent, &node).map(|p| {
                let children = &mut self.doc.node_mut(parent).unwrap().children;
                let copy = children.pop().unwrap();
                children.insert(at, copy);
                let mut out = p;
                *out.last_mut().unwrap() = at;
                out
            })
        } else {
            self.doc.paste_subtree(&path, &node)
        };
        self.finish_tree_edit(app, before, result);
    }

    pub(super) fn move_node(&mut self, app: &mut Program, target: &[usize]) {
        let Sel::Node(source) = self.sel.clone() else { return };
        let before = self.doc.clone();
        let result = self.doc.move_subtree(&source, target);
        self.finish_tree_edit(app, before, result);
    }

    fn finish_tree_edit(&mut self, app: &mut Program, before: FormDoc, result: Result<Vec<usize>, String>) {
        match result {
            Ok(path) => {
                let changed = self.doc != before;
                if changed {
                    self.undo.push((before, self.sel.clone()));
                    self.redo.clear();
                }
                self.sel = Sel::Node(path);
                if changed {
                    self.changed(app);
                } else {
                    self.refresh_selection(app);
                }
            }
            Err(e) => self.error(app, &e),
        }
    }

    pub(super) fn choose_move_target(&mut self, app: &mut Program) {
        let Sel::Node(source) = &self.sel else { return };
        if source.is_empty() {
            return;
        }
        let targets: Vec<_> = self
            .doc
            .walk()
            .into_iter()
            .filter(|(p, n)| n.is_layout() && !p.starts_with(source))
            .map(|(p, n)| {
                (
                    p.clone(),
                    format!(
                        "{} — {}",
                        if p.is_empty() { "Корень".into() } else { p.iter().map(|n| (n + 1).to_string()).collect::<Vec<_>>().join("/") },
                        n.caption()
                    ),
                )
            })
            .collect();
        let labels: Vec<_> = targets.iter().map(|(_, label)| label.clone()).collect();
        if let Some(i) = dialogs::choose(app, "Перенести в раскладку", &labels, 0) {
            self.move_node(app, &targets[i].0);
        }
    }
}
