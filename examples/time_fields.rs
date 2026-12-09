//! Время и длительность: сообщения, чтение данных, применение и сброс.
//! `cargo run --example time_fields`. Сброс восстанавливает последние применённые значения.

use std::time::Duration;
use tvision::layout::{item, HBox, VBox};
use tvision::*;

const CM_APPLY: u16 = 100;
const CM_RESET: u16 = 101;
const CM_CHANGED: u16 = 102;

/// Сообщения полей приходят соседям в окне. Передаём их обработчику приложения.
struct ClockEvents {
    vs: ViewState,
}

impl View for ClockEvents {
    tvision::impl_view_basics!();
    fn draw(&self, _: &mut DrawCtx) {}
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if matches!(ev.broadcast(), Some(m) if matches!(m.command, cm::TIME_CHANGED | cm::DURATION_CHANGED)) {
            ctx.post_command(CM_CHANGED, Info::None);
        }
    }
}

struct App {
    time: ViewId,
    duration: ViewId,
    preview: ViewId,
    saved: (TimeOfDay, Duration),
}

impl App {
    fn values(&self, app: &Program) -> Option<(TimeOfDay, Duration)> {
        Some((app.find::<TimePicker>(self.time)?.time()?, app.find::<DurationEdit>(self.duration)?.duration()?))
    }

    fn show(&self, app: &mut Program, action: &str) {
        let text = match self.values(app) {
            Some((time, duration)) => format!("{action}: {time}; длительность {}", format_duration(duration)),
            None => "Ввод не завершён: нужны ЧЧ:ММ:СС; длительность от 0 до 48 часов.".into(),
        };
        if let Some(preview) = app.find_mut::<StaticText>(self.preview) {
            preview.text = text;
        }
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        match ev.command() {
            Some(CM_CHANGED) => {
                self.show(app, "Изменено");
                ev.clear();
            }
            Some(CM_APPLY) => {
                if let Some(values) = self.values(app) {
                    self.saved = values;
                    self.show(app, "Применено");
                } else {
                    self.show(app, "Ошибка");
                }
                ev.clear();
            }
            Some(CM_RESET) => {
                if let Some(time) = app.find_mut::<TimePicker>(self.time) {
                    time.set_time(self.saved.0);
                }
                if let Some(duration) = app.find_mut::<DurationEdit>(self.duration) {
                    duration.set_duration(self.saved.1);
                }
                self.show(app, "Восстановлено");
                ev.clear();
            }
            _ => {}
        }
    }
}

fn open(app: &mut Program) -> App {
    let saved = (TimeOfDay::new(12, 30, 0).unwrap(), Duration::from_secs(5400));
    let mut w = Window::new(Rect::new(2, 2, 76, 19), "Время и длительность", 1);
    let title = w.add(StaticText::new(Rect::default(), "Выберите часть курсором; ↑ ↓ / PgUp PgDn / колесо или ▴▾."));
    let time = w.add(TimePicker::new(Rect::default(), saved.0));
    let duration = w.add(DurationEdit::new(Rect::default(), saved.1).with_range(Duration::ZERO, Duration::from_secs(48 * 3600)));
    let time_label = w.add(Label::new(Rect::default(), "~В~ремя:", Some(time)));
    let duration_label = w.add(Label::new(Rect::default(), "~Д~лительность:", Some(duration)));
    let apply = w.add(Button::new(Rect::default(), "~П~рименить", CM_APPLY, bf::NORMAL));
    let reset = w.add(Button::new(Rect::default(), "~С~бросить", CM_RESET, bf::NORMAL));
    let preview = w.add(StaticText::new(Rect::default(), ""));
    w.add(ClockEvents { vs: ViewState::new(Rect::default()) });
    w.set_layout(
        VBox::new()
            .margins(1, 1, 1, 1)
            .spacing(1)
            .add(item(title).min_height(2))
            .add(HBox::new().add(time_label).add(item(time).stretch(1)))
            .add(HBox::new().add(duration_label).add(item(duration).stretch(1)))
            .add(HBox::new().spacing(2).add(apply).add(reset))
            .add(item(preview).min_height(2)),
    );
    w.select(time);
    app.insert_window(w);
    let handler = App { time, duration, preview, saved };
    handler.show(app, "Текущие значения");
    handler
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut handler = open(&mut app);
    app.run(&mut handler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn change_apply_and_reset() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let mut h = open(&mut app);
        app.focus(h.time);
        app.handle(Event::KeyDown(KeyEvent::new(Key::Up, Mods::NONE)), Some(&mut h));
        app.pump(&mut h);
        let changed = h.values(&app).unwrap();
        assert_ne!(changed, h.saved);
        assert!(app.find::<StaticText>(h.preview).unwrap().text.starts_with("Изменено"));
        app.handle(Event::command_event(CM_APPLY), Some(&mut h));
        assert_eq!(h.saved, changed);
        app.find_mut::<DurationEdit>(h.duration).unwrap().set_duration(Duration::from_secs(999999));
        assert_eq!(h.values(&app).unwrap().1, Duration::from_secs(48 * 3600));
        app.handle(Event::command_event(CM_RESET), Some(&mut h));
        assert_eq!(h.values(&app), Some(changed));
        app.redraw();
        assert!(app.screen_text().contains("Восстановлено"));
    }

    #[test]
    fn incomplete_input_does_not_replace_saved_values() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let mut h = open(&mut app);
        let original = h.saved;
        app.find_mut::<TimePicker>(h.time).unwrap().il.set_text("25:00:00");
        app.handle(Event::command_event(CM_APPLY), Some(&mut h));
        assert_eq!(h.saved, original);
        assert!(app.find::<StaticText>(h.preview).unwrap().text.contains("Ввод не завершён"));
    }
}
