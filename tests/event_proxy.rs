//! Потокобезопасная доставка событий и жизненный цикл EventProxy.

use tvision::platform::HeadlessBackend;
use tvision::*;

#[test]
fn input_is_not_starved_by_background_messages() {
    let mut backend = HeadlessBackend::new(20, 5);
    backend.push_key(kb::F1);
    let mut app = Program::new(Box::new(backend), None, None);
    let proxy = app.event_proxy();
    for _ in 0..40 {
        proxy.send(Event::command_event(200)).unwrap();
    }
    for _ in 0..32 {
        assert_eq!(app.get_event().command(), Some(200));
    }
    assert_eq!(app.get_event(), Event::KeyDown(kb::F1));
    assert_eq!(app.get_event().command(), Some(200));
}

#[test]
fn modal_dialog_receives_background_command() {
    let mut app = Program::new(Box::new(HeadlessBackend::new(40, 12)), None, None);
    let proxy = app.event_proxy();
    std::thread::spawn(move || proxy.send(Event::command_event(cm::OK)).unwrap()).join().unwrap();
    let (result, _) = app.exec_dialog(Dialog::new(Rect::new(1, 1, 30, 8), "Фоновая команда"));
    assert_eq!(result, cm::OK);
}

#[test]
fn background_broadcast_reaches_desktop_while_modal_is_open() {
    use std::{cell::Cell as Count, rc::Rc};
    struct Watch {
        vs: ViewState,
        count: Rc<Count<usize>>,
    }
    impl View for Watch {
        tvision::impl_view_basics!();
        fn draw(&self, _: &mut DrawCtx) {}
        fn handle_event(&mut self, ev: &mut Event, _: &mut Ctx) {
            if matches!(ev, Event::Broadcast(m) if m.command == 200) {
                self.count.set(self.count.get() + 1);
            }
        }
    }
    let count = Rc::new(Count::new(0));
    let mut app = Program::new(Box::new(HeadlessBackend::new(40, 12)), None, None);
    let mut w = Window::new(Rect::new(0, 0, 38, 10), "Фон", 1);
    w.add(Watch { vs: ViewState::new(Rect::new(1, 1, 10, 2)), count: count.clone() });
    app.insert_window(w);
    let proxy = app.event_proxy();
    proxy.send(Event::Broadcast(Message::new(200))).unwrap();
    proxy.send(Event::command_event(cm::OK)).unwrap();
    let (result, _) = app.exec_dialog(Dialog::new(Rect::new(1, 1, 30, 8), "Модальный"));
    assert_eq!(result, cm::OK);
    assert_eq!(count.get(), 1);
}

#[test]
fn posting_wakes_blocked_ui_and_delivers_same_event() {
    use std::sync::{mpsc, Arc, Condvar, Mutex};
    use tvision::platform::{Backend, BackendWaker, RawEvent};
    struct Sleeping {
        state: Arc<(Mutex<bool>, Condvar)>,
        entered: mpsc::Sender<()>,
    }
    impl Backend for Sleeping {
        fn size(&self) -> Point {
            Point::new(20, 5)
        }
        fn waker(&self) -> Option<BackendWaker> {
            let state = self.state.clone();
            Some(Arc::new(move || {
                *state.0.lock().unwrap() = true;
                state.1.notify_one();
            }))
        }
        fn read(&mut self, _: std::time::Duration) -> Option<RawEvent> {
            self.entered.send(()).unwrap();
            let guard = self.state.0.lock().unwrap();
            // Длинный предел специально отличает настоящее пробуждение от polling.
            let (signaled, timeout) = self.state.1.wait_timeout_while(guard, std::time::Duration::from_secs(3), |v| !*v).unwrap();
            assert!(*signaled && !timeout.timed_out(), "EventProxy не пробудил Backend::read");
            None
        }
        fn flush(&mut self, _: &ScreenBuffer, _: Option<Point>, _: bool) {}
    }
    let (entered, waiting) = mpsc::channel();
    let mut app = Program::new(Box::new(Sleeping { state: Arc::new((Mutex::new(false), Condvar::new())), entered }), None, None);
    let proxy = app.event_proxy();
    let event = Event::Command(Message::with(200, Info::Str("из потока".into())));
    let copy = event.clone();
    let worker = std::thread::spawn(move || {
        waiting.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        proxy.send(copy).unwrap();
    });
    assert_eq!(app.get_event(), event);
    worker.join().unwrap();
}

#[test]
fn background_events_are_fifo_and_closed_with_program() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<EventProxy>();
    let mut app = Program::new(Box::new(HeadlessBackend::new(20, 5)), None, None);
    let proxy = app.event_proxy();
    let worker = proxy.clone();
    std::thread::spawn(move || {
        for i in 0..10 {
            worker.send(Event::Command(Message::with(200, Info::Int(i)))).unwrap();
        }
    })
    .join()
    .unwrap();
    for i in 0..10 {
        assert_eq!(app.get_event(), Event::Command(Message::with(200, Info::Int(i))));
    }
    drop(app);
    assert!(matches!(proxy.send(Event::command_event(201)), Err(std::sync::mpsc::TrySendError::Disconnected(_))));
}

#[test]
fn queue_is_bounded_and_full_error_keeps_payload() {
    let mut app = Program::new(Box::new(HeadlessBackend::new(20, 5)), None, None);
    let proxy = app.event_proxy();
    for _ in 0..tvision::event_proxy::EVENT_PROXY_CAPACITY {
        proxy.send(Event::command_event(200)).unwrap();
    }
    let rejected = Event::Command(Message::with(201, Info::Str("не потерять".into())));
    assert_eq!(proxy.send(rejected.clone()), Err(std::sync::mpsc::TrySendError::Full(rejected)));
    assert_eq!(app.get_event().command(), Some(200));
    proxy.send(Event::command_event(202)).unwrap();
}
