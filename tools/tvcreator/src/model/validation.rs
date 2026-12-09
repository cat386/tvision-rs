//! Проверка формы с привязкой к узлу; публичный `problems()` сохраняет `Vec<String>`.
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FormProblem {
    pub path: Option<Vec<usize>>,
    pub key: &'static str,
    pub message: String,
}

impl FormDoc {
    pub(crate) fn issues(&self) -> Vec<FormProblem> {
        let mut out = Vec::new();
        if !is_type_name(&self.name) {
            out.push(FormProblem {
                path: None,
                key: "form.name",
                message: format!("Имя формы «{}» должно быть именем типа Rust: латиница, с заглавной буквы.", self.name),
            });
        }
        let ws: Vec<_> = self.walk().into_iter().filter_map(|(p, n)| n.as_widget().map(|w| (p, w))).collect();
        for (i, (path, w)) in ws.iter().enumerate() {
            let mut issue = |key, message| out.push(FormProblem { path: Some(path.clone()), key, message });
            if !is_ident(&w.name) {
                issue("w.name", format!("Имя «{}» не годится для переменной Rust.", w.name));
            }
            if ws[..i].iter().any(|(_, x)| x.name == w.name) {
                issue("w.name", format!("Имя «{}» встречается дважды.", w.name));
            }
            if w.kind == WidgetKind::Label && !w.link.is_empty() && !ws.iter().any(|(_, x)| x.name == w.link && w.kind.can_link_to(x.kind)) {
                issue("w.link", format!("Подпись «{}» ссылается на несуществующий виджет «{}».", w.name, w.link));
            }
            if matches!(w.kind, WidgetKind::Combo | WidgetKind::History) && !ws.iter().any(|(_, x)| x.name == w.link && w.kind.can_link_to(x.kind)) {
                issue("w.link", format!("«{}» не связан со строкой ввода (свойство «Строка ввода»).", w.name));
            }
            if w.kind == WidgetKind::MultiCheckBoxes {
                if let Err(e) = check_states(w.items.len(), &w.states) {
                    issue("w.states", format!("«{}»: {}", w.name, e));
                }
            }
            if w.kind == WidgetKind::Button && command_value(self, &w.command).is_none() {
                issue("w.command", format!("Кнопка «{}»: команда «{}» — нужна OK, CANCEL, YES, NO, CLOSE, HELP или своя CM_ИМЯ.", w.name, w.command));
            }
            if w.kind == WidgetKind::TimePicker && !valid_time(&w.text) {
                issue("w.text", format!("«{}»: нужно время ЧЧ:ММ:СС от 00:00:00 до 23:59:59.", w.name));
            }
            if w.kind == WidgetKind::DurationEdit && !(w.min >= 0 && w.max >= w.min && valid_duration(&w.text, w.min as u64, w.max as u64)) {
                issue("w.text", format!("«{}»: нужна длительность ЧЧ:ММ:СС в заданном диапазоне.", w.name));
            }
        }
        out
    }
}
