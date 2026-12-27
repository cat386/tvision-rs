//! Правка формы: добавить, удалить, переставить, обернуть, отмена, свойства.

use super::*;

use crate::props::grid_value_for_doc;

impl Ide {
    pub(super) fn begin_property_transaction(&mut self) {
        if self.property_before.is_none() {
            self.property_before = Some((self.doc.clone(), self.sel.clone()));
        }
    }

    pub(super) fn finish_property_transaction(&mut self) {
        if let Some((before, sel)) = self.property_before.take() {
            if before != self.doc {
                self.undo.push((before, sel));
                if self.undo.len() > 200 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
        }
    }

    /// Зафиксировать ввод сетки до смены документа, выделения или сохранения.
    /// Ошибка оставляет введённое значение в сетке для исправления.
    pub(super) fn commit_properties(&mut self, app: &mut Program) -> bool {
        self.begin_property_transaction();
        let Some(ed) = app.find_mut::<PropEditor>(self.ids.3) else {
            self.finish_property_transaction();
            return true;
        };
        ed.commit();
        let values = ed.grid().properties().to_vec();
        let changes: Vec<_> = props(&self.doc, &self.sel)
            .into_iter()
            .filter_map(|meta| {
                let row = values.iter().find(|p| p.name == meta.label)?;
                let value = grid_value_for_doc(&meta.kind, row);
                (value != meta.value).then_some((meta.key, value))
            })
            .collect();
        for (key, value) in changes {
            if let Err(e) = self.apply_prop(app, key, &value) {
                self.error(app, &e);
                self.finish_property_transaction();
                if let Some(w) = app.find_mut::<MainWindow>(self.window) {
                    w.reveal_properties();
                }
                if let Some(c) = app.find_mut::<Canvas>(self.ids.2) {
                    c.selected = self.sel.clone();
                }
                if let Some(t) = app.find_mut::<TreeView>(self.ids.1) {
                    t.select_path(&sel_to_tree(&self.sel));
                    self.last_tree = t.cursor_path().map(|p| p.to_vec());
                }
                app.focus(self.ids.3);
                return false;
            }
        }
        self.finish_property_transaction();
        true
    }
    // ---------- правка ----------

    /// Добавить пункт палитры номер `i` у выделенного.
    pub fn add(&mut self, app: &mut Program, i: usize) {
        let Some(mut node) = palette_node(&self.doc, i) else { return };
        self.checkpoint();
        let at: Vec<usize> = match &self.sel {
            Sel::Form => vec![],
            Sel::Node(p) => p.clone(),
        };
        // Подпись перед полем подписывает его сама (как «buddy» в Qt), а
        // выпадающий список или история после строки ввода связываются с ней.
        let new_name = node.as_widget().map(|w| (w.name.clone(), w.kind));
        let path = self.doc.insert(&at, std::mem::replace(&mut node, Node::space(0)));
        if let (Some((name, kind)), Some(&idx)) = (new_name, path.last()) {
            if idx > 0 {
                let mut prev = path.clone();
                *prev.last_mut().unwrap() = idx - 1;
                let before = self.doc.node(&prev).and_then(|n| n.as_widget()).map(|w| (w.name.clone(), w.kind, w.link.is_empty()));
                if let Some((prev_name, prev_kind, prev_free)) = before {
                    if prev_kind == WidgetKind::Label && prev_free && prev_kind.can_link_to(kind) {
                        if let Some(w) = self.doc.node_mut(&prev).and_then(|n| n.as_widget_mut()) {
                            w.link = name;
                        }
                    } else if kind != WidgetKind::Label && kind.can_link_to(prev_kind) {
                        if let Some(w) = self.doc.node_mut(&path).and_then(|n| n.as_widget_mut()) {
                            w.link = prev_name;
                        }
                    }
                }
            }
        }
        self.sel = Sel::Node(path);
        self.changed(app);
    }

    pub fn delete(&mut self, app: &mut Program) {
        let Sel::Node(p) = self.sel.clone() else { return };
        if p.is_empty() {
            return;
        }
        self.checkpoint();
        let next = self.doc.remove(&p);
        // Подписи, чей виджет удалён, больше ничего не подписывают.
        let names: Vec<String> = self.doc.widgets().iter().map(|w| w.name.clone()).collect();
        let paths: Vec<Vec<usize>> = self.doc.walk().into_iter().map(|(p, _)| p).collect();
        for q in paths {
            if let Some(w) = self.doc.node_mut(&q).and_then(|n| n.as_widget_mut()) {
                if !w.link.is_empty() && !names.contains(&w.link) {
                    w.link.clear();
                }
            }
        }
        self.sel = next.map(Sel::Node).unwrap_or(Sel::Form);
        self.changed(app);
    }

    pub fn shift(&mut self, app: &mut Program, delta: i32) {
        let Sel::Node(p) = self.sel.clone() else { return };
        let before = self.doc.clone();
        if let Some(np) = self.doc.shift(&p, delta) {
            self.undo.push((before, self.sel.clone()));
            self.redo.clear();
            self.sel = Sel::Node(np);
            self.changed(app);
        }
    }

    pub fn wrap(&mut self, app: &mut Program, kind: LayoutKind) {
        self.checkpoint();
        let p = match &self.sel {
            Sel::Form => vec![],
            Sel::Node(p) => p.clone(),
        };
        let np = self.doc.wrap(&p, kind);
        self.sel = Sel::Node(np);
        self.changed(app);
    }

    pub fn undo(&mut self, app: &mut Program) {
        if let Some((d, s)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.doc, d), std::mem::replace(&mut self.sel, s)));
            self.changed(app);
        }
    }

    pub fn redo(&mut self, app: &mut Program) {
        if let Some((d, s)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.doc, d), std::mem::replace(&mut self.sel, s)));
            self.changed(app);
        }
    }

    /// Изменить свойство (без диалога — для тестов и Enter на флажках).
    pub fn apply_prop(&mut self, app: &mut Program, key: &str, value: &str) -> Result<(), String> {
        let before = self.doc.clone();
        match set_prop(&mut self.doc, &self.sel, key, value) {
            Ok(()) => {
                if self.doc != before {
                    if self.property_before.is_none() {
                        self.undo.push((before, self.sel.clone()));
                        if self.undo.len() > 200 {
                            self.undo.remove(0);
                        }
                        self.redo.clear();
                    }
                    self.changed(app);
                }
                Ok(())
            }
            Err(e) => {
                self.doc = before;
                Err(e)
            }
        }
    }

    /// Применить значение из [`PropertyGrid`] (пробел на флажке, F2, диалог).
    pub fn apply_grid_prop(&mut self, app: &mut Program, label: &str) {
        let row = props(&self.doc, &self.sel).into_iter().find(|p| p.label == label);
        let Some(meta) = row else { return };
        let Some(ed) = app.find::<PropEditor>(self.ids.3) else { return };
        let Some(gp) = ed.grid().properties().iter().find(|p| p.name == label) else { return };
        let value = grid_value_for_doc(&meta.kind, gp);
        if let Err(e) = self.apply_prop(app, meta.key, &value) {
            self.error(app, &e);
        }
    }

    /// Enter в свойствах: флажок и выбор — следующее значение, остальное —
    /// окно ввода.
    pub fn edit_prop(&mut self, app: &mut Program) {
        let Some(p) = self.current_prop(app) else { return };
        if self.edit_special_property(app, &p) {
            return;
        }
        if matches!(&p.kind, crate::props::PropKind::Choice(v) if v.is_empty()) {
            return; // только для чтения (класс)
        }
        let value = match next_value(&p) {
            Some(v) => v,
            None => match input_box(app, "Свойство", &format!("~{}~:", p.label), &p.value, 250) {
                Some(v) => v,
                None => return,
            },
        };
        if let Err(e) = self.apply_prop(app, p.key, &value) {
            self.error(app, &e);
        }
    }
}
