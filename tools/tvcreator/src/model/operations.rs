//! Копирование и перенос поддеревьев без изменения формата .tvui.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

impl FormDoc {
    pub(crate) fn paste_subtree(&mut self, selected: &[usize], source: &Node) -> Result<Vec<usize>, String> {
        if self.node(selected).is_none() {
            return Err("Место вставки больше не существует".into());
        }
        fn names(n: &Node, out: &mut Vec<String>) {
            if let Some(w) = n.as_widget() {
                out.push(w.name.clone());
            }
            for child in &n.children {
                names(child, out);
            }
        }
        let mut old = Vec::new();
        names(source, &mut old);
        let mut used: BTreeSet<_> = self.widgets().iter().map(|w| w.name.clone()).collect();
        let mut rename = BTreeMap::new();
        for name in old {
            if !is_ident(&name) || rename.contains_key(&name) {
                return Err("Поддерево содержит недопустимые или повторные имена".into());
            }
            let mut next = name.clone();
            let mut suffix = 1;
            while used.contains(&next) {
                next = if suffix == 1 { format!("{name}_copy") } else { format!("{name}_copy{suffix}") };
                suffix += 1;
            }
            used.insert(next.clone());
            rename.insert(name, next);
        }
        fn rewrite(n: &mut Node, rename: &BTreeMap<String, String>) {
            if let Some(w) = n.as_widget_mut() {
                w.name = rename[&w.name].clone();
                if let Some(link) = rename.get(&w.link) {
                    w.link = link.clone();
                }
            }
            for child in &mut n.children {
                rewrite(child, rename);
            }
        }
        let mut copy = source.clone();
        rewrite(&mut copy, &rename);
        Ok(self.insert(selected, copy))
    }

    pub(crate) fn move_subtree(&mut self, source: &[usize], target: &[usize]) -> Result<Vec<usize>, String> {
        if source.is_empty() || target.starts_with(source) {
            return Err("Нельзя переносить корень или помещать узел внутрь самого себя".into());
        }
        if !self.node(target).is_some_and(Node::is_layout) {
            return Err("Цель должна быть раскладкой".into());
        }
        if self.node(source).is_none() {
            return Err("Узел больше не существует".into());
        }
        let (index, parent) = source.split_last().unwrap();
        let mut adjusted = target.to_vec();
        if adjusted.len() > parent.len() && adjusted.starts_with(parent) && adjusted[parent.len()] > *index {
            adjusted[parent.len()] -= 1;
        }
        let node = self.node_mut(parent).unwrap().children.remove(*index);
        let dest = self.node_mut(&adjusted).unwrap();
        let index = dest.children.len();
        dest.children.push(node);
        adjusted.push(index);
        Ok(adjusted)
    }
}
