//! Список ошибок формы с переходом к соответствующему свойству.
use super::*;

impl Ide {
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
        let labels: Vec<_> = issues.iter().map(|p| p.message.clone()).collect();
        if let Some(i) = dialogs::choose(app, "Ошибки формы — Enter: перейти", &labels, 0) {
            self.goto_problem(app, &issues[i]);
        }
    }
}
