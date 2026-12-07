//! Фоновый поток отправляет сообщения в LogView: cargo run --example event_proxy.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;
use tvision::*;

const CM_BACKGROUND: u16 = 200;

struct App {
    log: ViewId,
}
impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if let Event::Command(m) = ev {
            if m.command == CM_BACKGROUND {
                if let Info::Str(text) = &m.info {
                    if let Some(log) = app.find_mut::<LogView>(self.log) {
                        log.push(LogLevel::Info, text);
                    }
                }
                ev.clear();
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut w = Window::new(Rect::new(1, 1, 78, 23), "EventProxy: фоновая задача", 1);
    let log = w.add(LogView::new(Rect::default(), None, None, 1000, 1_000_000));
    w.set_layout(tvision::layout::VBox::new().add(tvision::layout::item(log).stretch(1)));
    app.insert_window(w);
    let proxy = app.event_proxy();
    let stopped = Arc::new(AtomicBool::new(false));
    let worker_stop = stopped.clone();
    let worker = std::thread::spawn(move || {
        for i in 1..=100 {
            if worker_stop.load(Ordering::Relaxed) {
                break;
            }
            let event = Event::Command(Message::with(CM_BACKGROUND, Info::Str(format!("Сообщение {i} из фонового потока"))));
            // При закрытии UI или заполнении очереди прекращаем эту задачу.
            if proxy.send(event).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    app.run(&mut App { log });
    stopped.store(true, Ordering::Relaxed);
    worker.join().map_err(|_| std::io::Error::other("ошибка фонового потока"))?;
    Ok(())
}
