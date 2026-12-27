//! Проверка формы с привязкой к узлу; публичный `problems()` сохраняет `Vec<String>`.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FormProblem {
    pub path: Option<Vec<usize>>,
    pub key: &'static str,
    pub code: &'static str,
    pub message: String,
}

impl FormDoc {
    pub(crate) fn issues(&self) -> Vec<FormProblem> {
        let mut out = Vec::new();
        if !is_type_name(&self.name) {
            out.push(FormProblem {
                path: None,
                key: "form.name",
                code: "invalid-form-name",
                message: format!("Имя формы «{}» должно быть именем типа Rust: латиница, с заглавной буквы.", self.name),
            });
        }
        let mut custom = Vec::new();
        for w in self.widgets() {
            if w.kind == WidgetKind::Button
                && !BUILTIN_COMMANDS.iter().any(|(name, _, _)| *name == w.command)
                && is_command_name(&w.command)
                && !custom.contains(&w.command)
            {
                custom.push(w.command.clone());
            }
        }
        if self.command_base as usize + custom.len() > 256 {
            out.push(FormProblem {
                path: None,
                key: "form.command_base",
                code: "custom-command-range",
                message: format!(
                    "Свои команды не помещаются в диапазон u16: с номера {} и {} командами последняя выходит за 255.",
                    self.command_base,
                    custom.len()
                ),
            });
        }
        let ws: Vec<_> = self.walk().into_iter().filter_map(|(p, n)| n.as_widget().map(|w| (p, w))).collect();
        for (i, (path, w)) in ws.iter().enumerate() {
            let mut issue = |key, code, message| out.push(FormProblem { path: Some(path.clone()), key, code, message });
            if !is_ident(&w.name) {
                issue("w.name", "invalid-widget-name", format!("Имя «{}» не годится для переменной Rust.", w.name));
            }
            if ws[..i].iter().any(|(_, x)| x.name == w.name) {
                issue("w.name", "duplicate-widget-name", format!("Имя «{}» встречается дважды.", w.name));
            }
            if w.kind == WidgetKind::Label && !w.link.is_empty() && !ws.iter().any(|(_, x)| x.name == w.link && w.kind.can_link_to(x.kind)) {
                issue("w.link", "broken-label-link", format!("Подпись «{}» ссылается на несуществующий виджет «{}».", w.name, w.link));
            }
            if matches!(w.kind, WidgetKind::Combo | WidgetKind::History) && !ws.iter().any(|(_, x)| x.name == w.link && w.kind.can_link_to(x.kind)) {
                issue("w.link", "broken-input-link", format!("«{}» не связан со строкой ввода (свойство «Строка ввода»).", w.name));
            }
            if w.kind == WidgetKind::MultiCheckBoxes {
                if let Err(e) = check_states(w.items.len(), &w.states) {
                    issue("w.states", "invalid-multi-check-states", format!("«{}»: {}", w.name, e));
                }
            }
            if w.kind == WidgetKind::Button && command_value(self, &w.command).is_none() {
                issue(
                    "w.command",
                    "invalid-button-command",
                    format!("Кнопка «{}»: команда «{}» — нужна OK, CANCEL, YES, NO, CLOSE, HELP или своя CM_ИМЯ.", w.name, w.command),
                );
            }
            if w.kind == WidgetKind::TimePicker && !valid_time(&w.text) {
                issue("w.text", "invalid-time", format!("«{}»: нужно время ЧЧ:ММ:СС от 00:00:00 до 23:59:59.", w.name));
            }
            if w.kind == WidgetKind::DurationEdit && !(w.min >= 0 && w.max >= w.min && valid_duration(&w.text, w.min as u64, w.max as u64)) {
                issue("w.text", "invalid-duration", format!("«{}»: нужна длительность ЧЧ:ММ:СС в заданном диапазоне.", w.name));
            }
        }
        out
    }
}
