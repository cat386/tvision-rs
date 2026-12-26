//! Запуск: cargo run --example bar_widgets
//! Щёлкните по счётчику в любой панели и меняйте значение стрелками.
//! Tab и Shift+Tab переключают фокус в панели, Space нажимает кнопку,
//! F6 и F7 переводят фокус на верхний и нижний счётчики. Esc возвращает
//! фокус рабочему столу. F10 открывает меню, Alt+X завершает пример.

use tvision::*;

const APPLY: u16 = 200;

fn menu() -> Menu {
    Menu::new().submenu("~F~ile", Menu::new().item("~E~xit", cm::QUIT))
}

fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![StatusItem::new("~Alt-X~ Exit", kb::ALT_X, cm::QUIT)])]
}

struct Bar {
    progress: ViewId,
    counter: ViewId,
    button: ViewId,
    label: ViewId,
}

fn controls(alignment: BarAlignment) -> (BarWidgets, Bar) {
    let mut widgets = BarWidgets::new(alignment);
    let bounds = Rect::default();
    let progress = widgets.add(ProgressBar::new(bounds, 100), 16);
    let counter = widgets.add(SpinBox::new(bounds, 0, 100).with_step(10, 20), 8);
    let button = widgets.add(Button::new(bounds, "Apply", APPLY, bf::COMPACT), 9);
    let label = widgets.add(StaticText::new(bounds, "Готово"), 15);
    (widgets, Bar { progress, counter, button, label })
}

fn install(app: &mut Program) -> [Bar; 2] {
    let (top, menu) = controls(BarAlignment::Right);
    let (bottom, status) = controls(BarAlignment::Left);
    app.menu_bar_mut().unwrap().set_widgets(top);
    app.status_line_mut().unwrap().set_widgets(bottom);
    [menu, status]
}

struct App {
    bars: [Bar; 2],
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, event: &mut Event) {
        let bar = match event.key() {
            Some(KeyEvent { key: Key::F(6), mods: Mods::NONE }) => Some(&self.bars[0]),
            Some(KeyEvent { key: Key::F(7), mods: Mods::NONE }) => Some(&self.bars[1]),
            _ => None,
        };
        if let Some(bar) = bar {
            app.focus(bar.counter);
            event.clear();
        } else if let Event::Command(Message { command: APPLY, info: Info::Id(button) }) = event {
            if let Some(bar) = self.bars.iter().find(|bar| bar.button == *button) {
                let value = app.find::<SpinBox>(bar.counter).unwrap().value();
                app.find_mut::<ProgressBar>(bar.progress).unwrap().set_value(value);
                app.find_mut::<StaticText>(self.bars[1].label).unwrap().text = format!("Принято: {value}");
                app.request_redraw();
                event.clear();
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    let mut app = Program::with_terminal(Some(menu()), Some(status()))?;
    let bars = install(&mut app);
    app.run(&mut App { bars });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::{HeadlessBackend, RawEvent};

    fn setup(mut backend: HeadlessBackend) -> (Program, App) {
        backend.esc_budget = 0;
        let mut app = Program::new(Box::new(backend), Some(menu()), Some(status()));
        let bars = install(&mut app);
        (app, App { bars })
    }

    fn down(pos: Point) -> Event {
        Event::MouseDown(MouseEvent { pos, buttons: 1, ..Default::default() })
    }

    fn up(pos: Point) -> Event {
        Event::MouseUp(MouseEvent { pos, ..Default::default() })
    }

    fn press(app: &mut Program, handler: &mut App, key: KeyEvent) {
        app.handle(Event::KeyDown(key), Some(handler));
        app.pump(handler);
    }

    #[test]
    fn either_apply_button_shows_its_counter_in_the_status_line() {
        let (mut app, mut handler) = setup(HeadlessBackend::new(80, 10));
        for (index, value) in [(0, 30), (1, 70)] {
            let bar = &handler.bars[index];
            app.find_mut::<SpinBox>(bar.counter).unwrap().set_value(value);
            app.focus(bar.button);
            press(&mut app, &mut handler, KeyEvent::new(Key::Char(' '), Mods::NONE));
            let screen = app.screen_text();
            assert!(screen.lines().last().unwrap().contains(&format!("Принято: {value}")));
            assert!(screen.lines().next().unwrap().contains("Готово"));
        }
    }

    #[test]
    fn both_bars_route_clicks_keys_and_captured_mouse() {
        let (mut app, mut handler) = setup(HeadlessBackend::new(64, 10));
        for (index, y) in [0, 9].into_iter().enumerate() {
            let Bar { progress, counter, button, .. } = handler.bars[index];
            let spin = app.find::<SpinBox>(counter).unwrap();
            let arrow = Point::new(spin.vs.bounds().b.x - 2, y);
            app.handle(down(arrow), Some(&mut handler));
            app.handle(up(arrow), Some(&mut handler));
            assert_eq!(app.find::<SpinBox>(counter).unwrap().value(), 10);
            press(&mut app, &mut handler, KeyEvent::new(Key::Up, Mods::NONE));
            assert_eq!(app.find::<SpinBox>(counter).unwrap().value(), 20);
            press(&mut app, &mut handler, kb::TAB);
            assert!(app.find::<Button>(button).unwrap().vs.is_focused());
            press(&mut app, &mut handler, KeyEvent::new(Key::Char(' '), Mods::NONE));
            assert_eq!(app.find::<ProgressBar>(progress).unwrap().value(), 20);
            press(&mut app, &mut handler, KeyEvent::new(Key::BackTab, Mods::SHIFT));
            assert!(app.find::<SpinBox>(counter).unwrap().vs.is_focused());
            press(&mut app, &mut handler, KeyEvent::new(Key::Up, Mods::NONE));

            let button_pos = Point::new(app.find::<Button>(button).unwrap().vs.origin.x, y);
            app.handle(down(button_pos), Some(&mut handler));
            app.handle(up(Point::new(button_pos.x, 5)), Some(&mut handler));
            app.pump(&mut handler);
            assert_eq!(app.find::<ProgressBar>(progress).unwrap().value(), 20);
            app.handle(down(button_pos), Some(&mut handler));
            app.handle(up(button_pos), Some(&mut handler));
            app.pump(&mut handler);
            assert_eq!(app.find::<ProgressBar>(progress).unwrap().value(), 30);

            press(&mut app, &mut handler, kb::ESC);
            assert!(!app.find::<Button>(button).unwrap().vs.is_focused());
        }
    }

    #[test]
    fn native_menu_and_status_shortcuts_work_with_widget_focus() {
        let (mut app, mut handler) = setup(HeadlessBackend::new(64, 10));
        app.focus(handler.bars[1].counter);
        press(&mut app, &mut handler, kb::F10);
        press(&mut app, &mut handler, KeyEvent::new(Key::Down, Mods::NONE));
        assert!(app.screen_text().lines().skip(1).take(4).any(|line| line.contains("Exit")));
        press(&mut app, &mut handler, kb::F10);
        app.focus(handler.bars[0].button);
        press(&mut app, &mut handler, kb::ALT_X);
        assert!(!app.is_running());
    }

    #[test]
    fn native_menu_and_status_items_accept_clicks() {
        let (mut app, mut handler) = setup(HeadlessBackend::new(64, 10));
        app.handle(down(Point::new(2, 0)), Some(&mut handler));
        app.redraw();
        assert!(app.screen_text().lines().skip(1).take(4).any(|line| line.contains("Exit")));
        press(&mut app, &mut handler, kb::F10);
        let point = Point::new(2, 9);
        app.handle(down(point), Some(&mut handler));
        app.handle(up(point), Some(&mut handler));
        app.pump(&mut handler);
        assert!(!app.is_running());
    }

    #[test]
    fn text_input_receives_typing_and_paste_after_native_shortcuts() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(64, 10)), Some(menu()), Some(status()));
        let reserved = KeyEvent::new(Key::Char('q'), Mods::NONE);
        let status = app.status_line_mut().unwrap();
        status.defs[0].items.push(StatusItem::new("", reserved, APPLY));
        let mut widgets = BarWidgets::new(BarAlignment::Right);
        let input = widgets.add(InputLine::new(Rect::default(), 16), 18);
        app.menu_bar_mut().unwrap().set_widgets(widgets);
        app.focus(input);
        app.handle(Event::KeyDown(KeyEvent::new(Key::Char('a'), Mods::NONE)), None);
        app.handle(Event::Paste("bc".into()), None);
        app.handle(Event::KeyDown(reserved), None);
        assert_eq!(app.find::<InputLine>(input).unwrap().text(), "abc");
    }

    #[test]
    fn resizing_hides_the_tail_and_skips_a_hidden_button() {
        let mut backend = HeadlessBackend::new(64, 10);
        backend.input.push_back(RawEvent::Resize(Point::new(37, 10)));
        let (mut app, mut handler) = setup(backend);
        let Bar { progress, counter, button, .. } = handler.bars[1];
        app.focus(button);
        app.pump(&mut handler);
        let spin = app.find::<SpinBox>(counter).unwrap();
        assert!(spin.vs.is_focused());
        assert!(!app.find::<Button>(button).unwrap().vs.is_visible());
        assert_eq!(app.find::<ProgressBar>(progress).unwrap().vs.origin.x, 12);
        press(&mut app, &mut handler, kb::TAB);
        assert!(app.find::<SpinBox>(counter).unwrap().vs.is_focused());
        assert!(app.screen_text().lines().last().unwrap().contains("Alt-X Exit"));
        assert!(!app.screen_text().contains("Apply"));
    }
}
