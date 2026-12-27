//! Список ошибок формы с переходом к соответствующему свойству.
use super::*;

impl Ide {
    pub(super) fn fix_problem(&mut self, app: &mut Program, issue: &FormProblem) -> bool {
        self.checkpoint();
        let fixed = match issue.code {
            "invalid-form-name" => {
                self.doc.name = "Form1".into();
                true
            }
            "invalid-widget-name" => {
                if let Some(path) = &issue.path {
                    let prefix = self.doc.node(path).and_then(|n| n.as_widget()).map(|w| w.kind.prefix()).unwrap_or("widget");
                    let new = self.doc.unique_name(prefix);
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.name", &new).is_ok()
                } else {
                    false
                }
            }
            "duplicate-widget-name" => {
                if let Some(path) = &issue.path {
                    let prefix = self.doc.node(path).and_then(|n| n.as_widget()).map(|w| w.kind.prefix()).unwrap_or("widget");
                    let new = self.doc.unique_name(prefix);
                    if let Some(w) = self.doc.node_mut(path).and_then(|n| n.as_widget_mut()) {
                        w.name = new;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            "broken-label-link" | "broken-input-link" => {
                if let Some(path) = &issue.path {
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.link", "").is_ok()
                } else {
                    false
                }
            }
            "invalid-button-command" => {
                if let Some(path) = &issue.path {
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.command", "OK").is_ok()
                } else {
                    false
                }
            }
            "invalid-time" => {
                if let Some(path) = &issue.path {
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.text", "12:00:00").is_ok()
                } else {
                    false
                }
            }
            "invalid-duration" => {
                if let Some(path) = &issue.path {
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.text", "00:00:00").is_ok()
                } else {
                    false
                }
            }
            "invalid-multi-check-states" => {
                if let Some(path) = &issue.path {
                    set_prop(&mut self.doc, &Sel::Node(path.clone()), "w.states", "-+").is_ok()
                } else {
                    false
                }
            }
            _ => false,
        };
        if fixed {
            self.changed(app);
            self.info(app, "Проблема исправлена автоматически.");
        } else {
            self.undo.pop();
            self.info(app, "Для этой проблемы нет безопасного автоматического исправления.");
        }
        fixed
    }

    pub(super) fn goto_problem(&mut self, app: &mut Program, issue: &FormProblem) {
        self.sel = issue.path.clone().map(Sel::Node).unwrap_or(Sel::Form);
        if let Some(w) = app.find_mut::<MainWindow>(self.window) {
            w.reveal_properties();
        }
        self.refresh_selection(app);
        if let Some(meta) = props(&self.doc, &self.sel).iter().find(|p| p.key == issue.key) {
            if let Some(ed) = app.find_mut::<PropEditor>(self.ids.3) {
                ed.select_property(meta.label);
            }
        }
        app.focus(self.ids.3);
        self.last_message = issue.message.clone();
        app.notify(ToastLevel::Warning, "Проверка формы", &issue.message);
    }

    pub(super) fn show_problems(&mut self, app: &mut Program) {
        let issues = self.doc.issues();
        if issues.is_empty() {
            self.info(app, "\x03Проверка формы: ошибок не найдено.");
            return;
        }
        let labels: Vec<_> = issues.iter().map(|p| format!("{} [{}]", p.message, p.code)).collect();
        if let Some(i) = dialogs::choose(app, "Ошибки формы — Enter: перейти", &labels, 0) {
            let issue = &issues[i];
            if matches!(
                issue.code,
                "invalid-form-name"
                    | "invalid-widget-name"
                    | "duplicate-widget-name"
                    | "broken-label-link"
                    | "broken-input-link"
                    | "invalid-button-command"
                    | "invalid-time"
                    | "invalid-duration"
                    | "invalid-multi-check-states"
            ) {
                let answer = message_box(app, "Исправить автоматически или перейти к свойству?", mf::CONFIRMATION | mf::YES_NO_CANCEL);
                if answer == cm::YES {
                    let _ = self.fix_problem(app, issue);
                    return;
                }
                if answer == cm::CANCEL {
                    return;
                }
            }
            self.goto_problem(app, issue);
        }
    }
}
