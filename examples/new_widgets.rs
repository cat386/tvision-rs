//! Интерактивные примеры новых виджетов.
//!
//! Запуск: `cargo run --example new_widgets`. Enter активирует ссылку,
//! отправляет поиск или выбирает ошибку; пробел переключает флажки и секции.

use tvision::*;

struct EventLog {
    vs: ViewState,
    text: String,
}

impl EventLog {
    fn new(bounds: Rect) -> Self {
        Self { vs: ViewState::new(bounds), text: "измените виджет".into() }
    }
}

impl View for EventLog {
    tvision::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let attr = dc.color(1);
        dc.fill(self.vs.extent(), ' ', attr);
        dc.write_str(0, 0, &format!("Событие: {}", self.text), attr);
    }

    fn palette(&self) -> &'static [u8] {
        color::palettes::STATIC_TEXT
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        let Some(message) = ev.broadcast() else { return };
        self.text = match (message.command, &message.info) {
            (cm::SWITCH_CHANGED, Info::Progress { value, .. }) => {
                format!("автосохранение {}", if *value != 0 { "включено" } else { "выключено" })
            }
            (cm::SEGMENT_CHANGED, Info::Progress { value, .. }) => {
                let periods = ["День", "Неделя", "Месяц"];
                format!("период: {}", periods.get(*value as usize).copied().unwrap_or("неизвестно"))
            }
            (cm::SEARCH_CHANGED, Info::Text { text, .. }) => format!("поиск: {text}"),
            (cm::FILE_PICKER_CHANGED, Info::Text { text, .. }) => format!("файл: {text}"),
            (cm::VALIDATION_SELECTED, Info::Progress { value, .. }) => format!("выбрана ошибка №{}", value + 1),
            (cm::HYPERLINK_ACTIVATED, Info::Text { text, .. }) => format!("ссылка: {text}"),
            (cm::TIMELINE_SELECTED, Info::Progress { value, .. }) => format!("событие №{}", value + 1),
            (cm::ACCORDION_CHANGED, Info::Progress { value, .. }) => format!("секция №{} раскрыта или свёрнута", value + 1),
            _ => return,
        };
    }
}

fn build_dialog() -> Dialog {
    let mut dialog = Dialog::centered(78, 22, "Новые виджеты");

    dialog.add(StaticText::new(Rect::new(2, 0, 38, 1), "Переключатели и поля"));
    dialog.add(Switch::new(Rect::new(2, 1, 38, 2)).with_label("Автосохранение").with_value(true));
    dialog.add(StaticText::new(Rect::new(2, 2, 38, 3), "Период отчёта:"));
    dialog.add(SegmentedControl::new(Rect::new(2, 3, 38, 4), &[Segment::new("День"), Segment::new("Неделя"), Segment::new("Месяц")]));
    dialog.add(SearchField::new(Rect::new(2, 5, 38, 6), 80).with_placeholder("Введите запрос и нажмите Enter"));
    let mut file = FilePickerField::new(Rect::new(2, 7, 38, 8), "*.rs", 260);
    file.set_text("src/lib.rs");
    dialog.add(file);
    dialog.add(Hyperlink::new(Rect::new(2, 9, 38, 10), "~Д~окументация", "https://docs.rs/cat386-tvision"));
    dialog.add(Badge::new(Rect::new(2, 11, 38, 12), "Сборка проходит").with_tone(BadgeTone::Success));
    dialog.add(StaticText::new(Rect::new(2, 12, 38, 14), "Esc очищает поиск.\nСсылка сообщает адрес, но не открывает браузер."));
    dialog.add(EventLog::new(Rect::new(2, 14, 38, 16)));

    dialog.add(StaticText::new(Rect::new(40, 0, 76, 1), "Ошибки и история"));
    let mut validation = ValidationSummary::new(Rect::new(40, 1, 76, 6));
    validation.set_errors(vec!["Название проекта не задано".into(), "Не найден файл конфигурации".into(), "Путь вывода недоступен".into()]);
    dialog.add(validation);

    let mut timeline = Timeline::new(Rect::new(40, 7, 76, 12), 20);
    timeline.push_text("Проект открыт");
    timeline.push_text("Настройки изменены");
    timeline.push_text("Ожидание сборки");
    dialog.add(timeline);

    dialog.add(Accordion::new(
        Rect::new(40, 13, 76, 18),
        &[AccordionSection::open("Сборка", "cargo test завершился успешно"), AccordionSection::new("Подсказка", "Стрелки выбирают секцию")],
    ));

    dialog.add(Button::new(Rect::new(63, 18, 75, 20), "~З~акрыть", cm::CLOSE, bf::NORMAL));
    dialog
}

struct App;
impl AppHandler for App {}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    app.insert_window(build_dialog());
    app.run(&mut App);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    fn open_headless(dialog: Dialog) -> (Program, App) {
        locale::set_language(locale::Language::Ru);
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        app.insert_window(dialog);
        (app, App)
    }

    fn widget_id<T: View>(dialog: &Dialog) -> ViewId {
        dialog.win.group.children.iter().find(|child| child.as_any().is::<T>()).expect("виджет примера").vs().id
    }

    fn press(app: &mut Program, handler: &mut App, key: Key) {
        app.handle(Event::KeyDown(KeyEvent::new(key, Mods::NONE)), Some(handler));
    }

    #[test]
    fn all_new_widgets_render_in_the_showcase() {
        let (mut app, _) = open_headless(build_dialog());
        app.redraw();
        let screen = app.screen_text();
        for text in ["Автосохранение", "Неделя", "src/lib.rs", "Документация", "Сборка", "Название проекта", "Проект открыт", "Подсказка"]
        {
            assert!(screen.contains(text), "не найдено {text:?}:\n{screen}");
        }
    }

    #[test]
    fn controls_send_events_to_the_log() {
        let dialog = build_dialog();
        let switch = widget_id::<Switch>(&dialog);
        let period = widget_id::<SegmentedControl>(&dialog);
        let search = widget_id::<SearchField>(&dialog);
        let validation = widget_id::<ValidationSummary>(&dialog);
        let log = widget_id::<EventLog>(&dialog);
        let (mut app, mut handler) = open_headless(dialog);

        app.focus(switch);
        press(&mut app, &mut handler, Key::Char(' '));
        assert!(!app.find::<Switch>(switch).unwrap().is_on());

        app.focus(period);
        press(&mut app, &mut handler, Key::Right);
        assert_eq!(app.find::<SegmentedControl>(period).unwrap().selected(), 1);

        app.find_mut::<SearchField>(search).unwrap().set_text("форма");
        app.focus(search);
        press(&mut app, &mut handler, Key::Enter);

        app.find_mut::<ValidationSummary>(validation).unwrap().focus_error(1);
        app.focus(validation);
        press(&mut app, &mut handler, Key::Enter);

        app.redraw();
        let screen = app.screen_text();
        assert!(screen.contains("Событие: выбрана ошибка №2"), "{screen}");
        assert!(app.find::<EventLog>(log).is_some());
    }
}
