//! Мастер создания задачи: проверка страниц, возврат, завершение и отмена.
//! `cargo run --example wizard`. F2 — мастер; Alt+N / Alt+B — вперёд / назад.
//! Название обязательно; число копий — от 1 до 9. «Готово» применяет данные.

use tvision::*;

const CM_TASK: u16 = 100;

#[derive(Clone, Debug, PartialEq)]
struct Task {
    title: String,
    copies: i64,
    notify: bool,
}

impl Default for Task {
    fn default() -> Self {
        Self { title: "Архивирование".into(), copies: 3, notify: true }
    }
}

struct Fields {
    title: ViewId,
    copies: ViewId,
    notify: ViewId,
}

fn task_wizard(task: &Task) -> (WizardDialog, Fields) {
    let mut w = WizardDialog::new("Создать задачу", 62, 18);
    let first = w.add_step("Название");
    let page = w.page_mut(first);
    // Проверка ухода с шага должна пройти через группу страницы к её полям.
    page.vs.options |= of::VALIDATE;
    let mut title = InputLine::new(Rect::new(1, 2, 55, 3), 50)
        .with_validator(FnValidator {
            f: |s: &str| !s.trim().is_empty(), message: "Введите непустое название задачи.".into()
        });
    title.set_text(&task.title);
    title.vs.options |= of::VALIDATE;
    let title = page.add(title);
    page.add(Label::new(Rect::new(1, 1, 35, 2), "~Н~азвание задачи:", Some(title)));
    page.add(StaticText::new(Rect::new(1, 5, 55, 7), "Пустое название не позволит перейти дальше.\nAlt+N или кнопка «Далее» — следующий шаг."));
    page.select_id(title, &mut Ctx::new());

    let second = w.add_step("Параметры");
    let page = w.page_mut(second);
    page.vs.options |= of::VALIDATE;
    let mut copies = InputLong::new(Rect::new(18, 2, 24, 3), 1, 1, 9, 0, "Копии");
    copies.set_value(task.copies);
    copies.il.vs.options |= of::VALIDATE;
    let copies = page.add(copies);
    page.add(Label::new(Rect::new(1, 2, 17, 3), "~К~опий (1–9):", Some(copies)));
    let mut notify = Cluster::check_boxes(Rect::new(1, 4, 55, 5), &["~У~ведомить о завершении"]);
    notify.value = u32::from(task.notify);
    let notify = page.add(notify);
    page.add(StaticText::new(Rect::new(1, 6, 55, 8), "«Назад» сохраняет введённые поля.\n«Готово» применяет задачу; Esc отменяет изменения."));
    (w, Fields { title, copies, notify })
}

impl Task {
    fn apply(&mut self, command: u16, w: &WizardDialog, fields: &Fields) {
        if command == cm::OK {
            // Поля лежат на разных страницах; find ищет по всему дереву групп.
            let group = &w.dlg.win.group;
            self.title = group.find::<InputLine>(fields.title).unwrap().text();
            self.copies = group.find::<InputLong>(fields.copies).unwrap().value();
            self.notify = group.find::<Cluster>(fields.notify).unwrap().mark(0);
        }
    }
}

struct App(Task);

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(CM_TASK) {
            ev.clear();
            let (wizard, fields) = task_wizard(&self.0);
            let (command, wizard) = app.exec_dialog(wizard);
            self.0.apply(command, &wizard, &fields);
            if command == cm::OK {
                message_box(
                    app,
                    &format!("Задача: {}\nКопий: {}\nУведомление: {}", self.0.title, self.0.copies, self.0.notify),
                    mf::INFORMATION | mf::OK_BUTTON,
                );
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let status = vec![StatusDef::all(vec![StatusItem::new("~F2~ Мастер", kb::F2, CM_TASK), StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    app.put_event(Event::command_event(CM_TASK));
    app.run(&mut App(Task::default()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn validates_pages_and_retains_fields_when_going_back() {
        let (mut w, fields) = task_wizard(&Task::default());
        let mut ctx = Ctx::new();
        w.dlg.win.group.find_mut::<InputLine>(fields.title).unwrap().set_text(" ");
        assert!(!w.wizard_mut().unwrap().next(&mut ctx));
        assert_eq!(w.current_page(), 0);
        w.dlg.win.group.find_mut::<InputLine>(fields.title).unwrap().set_text("Резервная копия");
        assert!(w.wizard_mut().unwrap().next(&mut ctx));
        w.dlg.win.group.find_mut::<InputLong>(fields.copies).unwrap().il.set_text("0");
        assert!(!w.wizard_mut().unwrap().can_finish(&mut ctx));
        w.dlg.win.group.find_mut::<InputLong>(fields.copies).unwrap().set_value(7);
        assert!(w.wizard_mut().unwrap().back(&mut ctx));
        assert_eq!(w.dlg.win.group.find::<InputLine>(fields.title).unwrap().text(), "Резервная копия");
        assert!(w.wizard_mut().unwrap().next(&mut ctx));
        assert_eq!(w.dlg.win.group.find::<InputLong>(fields.copies).unwrap().value(), 7);
        assert!(w.wizard_mut().unwrap().can_finish(&mut ctx));
    }

    #[test]
    fn keyboard_finish_reads_data_and_escape_keeps_model() {
        let mut backend = HeadlessBackend::new(80, 25);
        backend.push_key(kb::alt('N'));
        backend.push_key(kb::ENTER);
        let mut app = Program::new(Box::new(backend), None, None);
        let task = Task::default();
        let (w, fields) = task_wizard(&task);
        let (command, w) = app.exec_dialog(w);
        assert_eq!(command, cm::OK);
        let mut result = Task { title: String::new(), copies: 1, notify: false };
        result.apply(command, &w, &fields);
        assert_eq!(result, task);

        let mut backend = HeadlessBackend::new(80, 25);
        backend.push_key(kb::ESC);
        let mut app = Program::new(Box::new(backend), None, None);
        let (w, fields) = task_wizard(&Task { title: "Отменённая задача".into(), ..task.clone() });
        let (command, w) = app.exec_dialog(w);
        assert_eq!(command, cm::CANCEL);
        result.apply(command, &w, &fields);
        assert_eq!(result, task);
    }
}
