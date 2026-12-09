//! Редакторы связей, списков и многострочного текста.
use super::*;

impl Ide {
    pub(super) fn link_choices(&self) -> Vec<String> {
        let mut choices = vec![String::new()];
        let Sel::Node(path) = &self.sel else { return choices };
        let Some(me) = self.doc.node(path).and_then(Node::as_widget) else { return choices };
        choices.extend(self.doc.widgets().into_iter().filter(|w| me.name != w.name && me.kind.can_link_to(w.kind)).map(|w| w.name.clone()));
        choices
    }

    pub(super) fn apply_list_lines(&mut self, app: &mut Program, text: &str) -> Result<(), String> {
        let items: Vec<_> = text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line).to_string()).collect();
        if text.is_empty() {
            return Err("Нужен хотя бы один пункт.".into());
        }
        let Sel::Node(path) = &self.sel else { return Err("Выберите виджет".into()) };
        let widget = self.doc.node(path).and_then(Node::as_widget).ok_or("Выберите виджет")?;
        if items.len() > 32 && matches!(widget.kind, WidgetKind::CheckBoxes | WidgetKind::RadioButtons) {
            return Err("Не больше 32 пунктов.".into());
        }
        if widget.kind == WidgetKind::MultiCheckBoxes {
            check_states(items.len(), &widget.states)?;
        }
        if widget.items != items {
            self.checkpoint();
            let Sel::Node(path) = &self.sel else { unreachable!() };
            self.doc.node_mut(path).unwrap().as_widget_mut().unwrap().items = items;
            self.changed(app);
        }
        Ok(())
    }

    pub(super) fn edit_special_property(&mut self, app: &mut Program, p: &Prop) -> bool {
        if p.key == "w.link" {
            let options = self.link_choices();
            let labels: Vec<_> = options.iter().map(|s| if s.is_empty() { "Без связи".into() } else { s.clone() }).collect();
            let focused = options.iter().position(|s| s == &p.value).unwrap_or(0);
            if let Some(i) = dialogs::choose(app, p.label, &labels, focused) {
                if let Err(e) = self.apply_prop(app, p.key, &options[i]) {
                    self.error(app, &e);
                }
            }
            return true;
        }
        let widget = match &self.sel {
            Sel::Node(path) => self.doc.node(path).and_then(Node::as_widget),
            _ => None,
        };
        let Some(widget) = widget else { return false };
        let list = matches!(p.kind, crate::props::PropKind::List);
        let multiline = (p.key == "w.text" && matches!(widget.kind, WidgetKind::StaticText | WidgetKind::Markdown | WidgetKind::DiffView))
            || (p.key == "w.items" && widget.kind == WidgetKind::DiffView);
        if !list && !multiline {
            return false;
        }
        let value = if list {
            widget.items.join("\n")
        } else if p.key == "w.items" {
            widget.items.first().cloned().unwrap_or_default()
        } else {
            widget.text.clone()
        };
        if let Some(value) = dialogs::edit_text(app, if list { "Пункты — по одному на строку" } else { "Многострочный текст" }, &value)
        {
            let result = if list {
                self.apply_list_lines(app, &value)
            } else {
                // Прямое присваивание сохраняет буквальные \n и ';', не смешивая
                // содержимое Memo с коротким текстовым представлением сетки.
                self.checkpoint();
                let Sel::Node(path) = &self.sel else { unreachable!() };
                let w = self.doc.node_mut(path).unwrap().as_widget_mut().unwrap();
                if p.key == "w.items" {
                    w.items = vec![value];
                } else {
                    w.text = value;
                }
                self.changed(app);
                Ok(())
            };
            if let Err(e) = result {
                self.error(app, &e);
            }
        }
        true
    }
}
