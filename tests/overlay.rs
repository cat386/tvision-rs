//! Таймеры, всплывающие уведомления и подсказки на «невидимом» терминале.

use std::time::Duration;

use tvision::platform::HeadlessBackend;
use tvision::*;

struct Nop;
impl AppHandler for Nop {}

fn app() -> Program {
    Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None)
}

/// Представление, которое считает сообщения своего таймера.
struct Ticker {
    vs: ViewState,
    ticks: u32,
    timer: Option<TimerId>,
    repeat: bool,
}

impl View for Ticker {
    tvision::impl_view_basics!();
    fn draw(&self, _dc: &mut DrawCtx) {}
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        // Таймер запускается при первом событии (например, COMMAND_SET_CHANGED).
        if self.timer.is_none() {
            let id = self.vs.id;
            self.timer = Some(if self.repeat {
                ctx.start_repeating_timer(id, Duration::from_millis(500))
            } else {
                ctx.start_timer(id, Duration::from_millis(500))
            });
        }
        if self.timer.is_some_and(|t| t.matches(ev)) {
            self.ticks += 1;
            ev.clear();
        }
    }
}

fn ticker_window(app: &mut Program, repeat: bool) -> (ViewId, ViewId) {
    let mut w = Window::new(Rect::new(0, 0, 20, 6), "Таймер", 0);
    let t = w.add(Ticker { vs: ViewState::new(Rect::new(1, 1, 5, 2)), ticks: 0, timer: None, repeat });
    (app.insert_window(w), t)
}

fn ticks(app: &Program, id: ViewId) -> u32 {
    app.find::<Ticker>(id).map(|t| t.ticks).unwrap()
}

#[test]
fn one_shot_and_repeating_timers() {
    let mut app = app();
    let (_, once) = ticker_window(&mut app, false);
    let (w2, rep) = ticker_window(&mut app, true);
    app.pump(&mut Nop);
    assert_eq!((ticks(&app, once), ticks(&app, rep)), (0, 0), "ещё рано");
    app.advance_timers(Duration::from_millis(600));
    app.pump(&mut Nop);
    assert_eq!((ticks(&app, once), ticks(&app, rep)), (1, 1));
    app.advance_timers(Duration::from_millis(600));
    app.pump(&mut Nop);
    assert_eq!((ticks(&app, once), ticks(&app, rep)), (1, 2), "одноразовый больше не срабатывает");
    // Окно закрыто — его таймер снимается при срабатывании.
    let r = app.ctx.timer_active(TimerId(2));
    assert!(r);
    app.group.find_mut::<Desktop>(app.desktop_id).unwrap().group.remove(w2);
    app.advance_timers(Duration::from_millis(600));
    app.pump(&mut Nop);
    assert!(!app.ctx.timer_active(TimerId(2)));
}

#[test]
fn toasts_stack_expire_and_close_on_click() {
    let mut app = app();
    app.notify(ToastLevel::Success, "Сохранено", "Файл записан");
    app.show_toast(Toast::new(ToastLevel::Error, "Ошибка", "Нет связи").with_duration(Duration::ZERO));
    app.redraw();
    let text = app.screen_text();
    assert!(text.contains("✔ Сохранено"), "{text}");
    assert!(text.contains("│ Нет связи │"), "{text}");
    assert_eq!(app.toasts().len(), 2);
    // Последнее — в правом нижнем углу: рамка заканчивается в x = 78, y = 23.
    assert_eq!(app.screen().line_text(23).chars().nth(78), Some('╯'));
    // Щелчок по нижнему уведомлению закрывает его.
    let m = MouseEvent { pos: Point::new(75, 22), buttons: tvision::event::MB_LEFT, ..Default::default() };
    app.handle(Event::MouseDown(m), None);
    assert_eq!(app.toasts().len(), 1);
    assert_eq!(app.toasts()[0].title, "Сохранено");
}

#[test]
fn tooltip_after_hover() {
    let mut app = app();
    app.tooltip_delay = Duration::ZERO;
    let mut d = Dialog::new(Rect::new(10, 5, 50, 15), "Диалог");
    let ok = d.add(Button::new(Rect::new(5, 3, 15, 5), "O~K~", cm::OK, bf::DEFAULT));
    app.insert_window(d);
    app.set_tooltip(ok, "Сохранить и закрыть");
    // Кнопка на экране: диалог (10, 5) + (5, 3) = (15, 8).
    let at = Point::new(17, 8);
    app.handle(Event::MouseMove(MouseEvent { pos: at, ..Default::default() }), None);
    assert_eq!(app.current_tooltip().map(|t| t.text), Some("Сохранить и закрыть".into()));
    app.redraw();
    assert!(app.screen().line_text(9).contains(" Сохранить и закрыть "), "{}", app.screen_text());
    // Любая клавиша прячет подсказку.
    app.handle(Event::KeyDown(KeyEvent::new(Key::Char('x'), Mods::NONE)), None);
    assert_eq!(app.current_tooltip(), None);
    // Над пустым местом диалога подсказки нет.
    app.handle(Event::MouseMove(MouseEvent { pos: Point::new(40, 12), ..Default::default() }), None);
    assert_eq!(app.current_tooltip(), None);
}
