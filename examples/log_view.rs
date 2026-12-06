//! Ограниченный журнал с фильтром и автопрокруткой.
//! cargo run --example log_view

use std::time::{Duration, Instant};
use tvision::*;

const ADD: u16 = 220;
const FILTER: u16 = 221;
const WARNINGS: u16 = 222;
const FOLLOW: u16 = 223;
const CLEAR: u16 = 224;

struct App {
    log: ViewId,
    status: ViewId,
    query: String,
    counter: u64,
    last_message: Instant,
}

impl App {
    fn update(&self, app: &mut Program, mut action: impl FnMut(&mut LogView)) {
        let mut status = String::new();
        app.group.call_on(self.log, &mut app.ctx, &mut |view, ctx| {
            let log = view.as_any_mut().downcast_mut::<LogView>().unwrap();
            action(log);
            log.sync(ctx);
            status = format!(
                "Записей: {} / {}. {}. Уровень: {}. Фильтр: {}",
                log.visible_len(),
                log.len(),
                if log.follow() { "Слежение" } else { "Пауза" },
                log.min_level().as_str(),
                self.query
            );
        });
        if let Some(text) = app.find_mut::<StaticText>(self.status) {
            text.text = status;
        }
    }

    fn add(&mut self, app: &mut Program) {
        self.counter += 1;
        let level = match self.counter % 5 {
            0 => LogLevel::Error,
            3 => LogLevel::Warning,
            _ => LogLevel::Info,
        };
        let text = format!(
            "Сообщение {}: {}",
            self.counter,
            match level {
                LogLevel::Error => "ошибка соединения",
                LogLevel::Warning => "долгий ответ",
                _ => "операция завершена",
            }
        );
        self.update(app, |log| {
            log.push(level, &text);
        });
        self.last_message = Instant::now();
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, event: &mut Event) {
        match event.command() {
            Some(ADD) => self.add(app),
            Some(FILTER) => {
                if let Some(query) = input_box(app, "Поиск в журнале", "Содержит:", &self.query, 60) {
                    self.query = query;
                    self.update(app, |log| log.set_filter(&self.query));
                }
            }
            Some(WARNINGS) => self.update(app, |log| {
                log.set_min_level(if log.min_level() == LogLevel::Trace { LogLevel::Warning } else { LogLevel::Trace });
            }),
            Some(FOLLOW) => self.update(app, |log| log.set_follow(!log.follow())),
            Some(CLEAR) => self.update(app, LogView::clear),
            _ => return,
        }
        event.clear();
    }

    fn idle(&mut self, app: &mut Program) {
        if self.last_message.elapsed() >= Duration::from_secs(1) {
            self.add(app);
        } else {
            self.update(app, |_| {});
        }
    }
}

fn window() -> (Window, ViewId, ViewId) {
    let mut window = Window::new(Rect::new(1, 1, 79, 22), "LogView: учебный журнал", 1);
    let vertical = window.standard_scroll_bar(true);
    let horizontal = window.standard_scroll_bar(false);
    let mut log = LogView::new(Rect::new(1, 1, 77, 18), Some(vertical), Some(horizontal), 2000, 1024 * 1024);
    log.table.set_columns(vec![TableColumn::new(8), TableColumn::new(7), TableColumn::new(55)]);
    log.table.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
    let log = window.add(log);
    let mut text = StaticText::new(Rect::new(2, 18, 75, 20), "");
    text.vs.grow_mode = gf::GROW_LO_Y | gf::GROW_HI_Y | gf::GROW_HI_X;
    let status = window.add(text);
    window.select(log);
    (window, log, status)
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~Ж~урнал",
        Menu::new()
            .item_key("Добавить сообщение", ADD, kb::F2, "F2")
            .item_key("Фильтр", FILTER, kb::F3, "F3")
            .item_key("Все / предупреждения", WARNINGS, kb::f(4), "F4")
            .item_key("Слежение / пауза", FOLLOW, kb::F5, "F5")
            .item_key("Очистить", CLEAR, kb::F6, "F6")
            .separator()
            .item_key("Выход", cm::QUIT, kb::ALT_X, "Alt-X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Добавить", kb::F2, ADD),
        StatusItem::new("~F3~ Фильтр", kb::F3, FILTER),
        StatusItem::new("~F5~ Пауза", kb::F5, FOLLOW),
        StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    let (window, log, status) = window();
    app.insert_window(window);
    let mut handler = App { log, status, query: String::new(), counter: 0, last_message: Instant::now() };
    handler.add(&mut app);
    app.run(&mut handler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_add_filter_pause_and_clear_the_demo() {
        let mut backend = tvision::platform::HeadlessBackend::new(80, 25);
        backend.esc_budget = 0;
        let mut app = Program::new(Box::new(backend), None, None);
        let (window, log, status) = window();
        app.insert_window(window);
        let mut handler = App { log, status, query: String::new(), counter: 0, last_message: Instant::now() };
        for _ in 0..5 {
            handler.handle_event(&mut app, &mut Event::command_event(ADD));
        }
        handler.handle_event(&mut app, &mut Event::command_event(WARNINGS));
        let view = app.find::<LogView>(log).unwrap();
        assert_eq!((view.len(), view.visible_len()), (5, 2));
        handler.query = "соединения".into();
        handler.update(&mut app, |view| view.set_filter(&handler.query));
        assert_eq!(app.find::<LogView>(log).unwrap().visible_len(), 1);
        handler.handle_event(&mut app, &mut Event::command_event(FOLLOW));
        assert!(!app.find::<LogView>(log).unwrap().follow());
        app.redraw();
        assert!(app.screen_text().contains("ERROR"));
        assert!(app.screen_text().contains("ошибка соединения"));
        handler.handle_event(&mut app, &mut Event::command_event(CLEAR));
        assert!(app.find::<LogView>(log).unwrap().is_empty());
    }
}
