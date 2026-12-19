use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

struct TestBackend {
    frames: Rc<Cell<usize>>,
    events: Rc<RefCell<VecDeque<RawEvent>>>,
}

impl Backend for TestBackend {
    fn size(&self) -> Point {
        Point::new(80, 25)
    }

    fn read(&mut self, _: Duration) -> Option<RawEvent> {
        self.events.borrow_mut().pop_front()
    }

    fn flush(&mut self, _: &ScreenBuffer, _: Option<Point>, _: bool) {
        self.frames.set(self.frames.get() + 1);
    }
}

#[derive(Default)]
struct IdleCount(usize);

impl AppHandler for IdleCount {
    fn idle(&mut self, _: &mut Program) {
        self.0 += 1;
    }
}

#[test]
fn idle_skips_frames_but_keeps_polling_and_honors_redraw_requests() {
    let frames = Rc::new(Cell::new(0));
    let mut app = Program::new(Box::new(TestBackend { frames: frames.clone(), events: Default::default() }), None, None);
    let mut idle = IdleCount::default();
    app.set_idle_redraw_interval(Some(Duration::from_secs(60)));
    app.pump(&mut NoHandler);
    frames.set(0);
    for _ in 0..10 {
        app.step(&mut idle);
    }
    assert_eq!(idle.0, 10);
    assert_eq!(frames.get(), 0);

    app.request_redraw();
    app.pump(&mut idle);
    assert_eq!(frames.get(), 1);
    app.last_redraw = Some(Instant::now() - Duration::from_secs(60));
    app.step(&mut idle);
    assert_eq!(frames.get(), 2);

    app.set_idle_redraw_interval(None);
    app.step(&mut idle);
    app.step(&mut idle);
    assert_eq!(frames.get(), 4);
}

#[test]
fn input_resize_timer_and_toast_schedule_a_frame() {
    let frames = Rc::new(Cell::new(0));
    let events = Rc::new(RefCell::new(VecDeque::new()));
    let mut app = Program::new(Box::new(TestBackend { frames: frames.clone(), events: events.clone() }), None, None);
    app.set_idle_redraw_interval(Some(Duration::from_secs(60)));
    app.pump(&mut NoHandler);
    frames.set(0);

    events.borrow_mut().push_back(RawEvent::Key(crate::kb::ENTER));
    app.pump(&mut NoHandler);
    assert_eq!(frames.get(), 1);

    events.borrow_mut().push_back(RawEvent::Resize(Point::new(90, 30)));
    app.pump(&mut NoHandler);
    assert_eq!(frames.get(), 2);

    app.ctx.start_timer(app.desktop_id, Duration::ZERO);
    app.pump(&mut NoHandler);
    assert_eq!(frames.get(), 3);

    app.notify(ToastLevel::Info, "Title", "Text");
    app.pump(&mut NoHandler);
    assert_eq!(frames.get(), 4);
    app.toasts[0].shown -= Duration::from_secs(60);
    app.pump(&mut NoHandler);
    assert_eq!(frames.get(), 5);
}
