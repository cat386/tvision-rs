#![cfg(any(target_os = "linux", windows))]
use std::time::{Duration, Instant};
use tvision::{platform::HeadlessBackend, program::NoHandler, pty::PtySession, *};

#[test]
fn native_session_updates_widget_through_event_proxy() {
    let mut backend = HeadlessBackend::new(100, 30);
    backend.esc_budget = 0;
    let mut app = Program::new(Box::new(backend), None, None);
    #[cfg(windows)]
    let session = PtySession::spawn("cmd.exe", &["/D", "/Q"], Point::new(96, 26)).unwrap();
    #[cfg(target_os = "linux")]
    let session = PtySession::spawn("/bin/sh", &[], Point::new(96, 26)).unwrap();
    let terminal = InteractiveTerminal::new(Rect::default(), session, app.event_proxy()).unwrap();
    let mut w = Window::new(Rect::new(1, 1, 99, 29), "PTY", 1);
    let id = w.add(terminal);
    w.set_layout(layout::VBox::new().add(layout::item(id).stretch(1)));
    w.select(id);
    app.insert_window(w);
    #[cfg(windows)]
    app.put_event(Event::Paste("echo TVISION_WIDGET\r\nexit\r\n".into()));
    #[cfg(target_os = "linux")]
    app.put_event(Event::Paste("printf 'TVISION_WIDGET\\n'\nexit\n".into()));
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        app.pump(&mut NoHandler);
        let terminal = app.find::<InteractiveTerminal>(id).unwrap();
        if terminal.exit_status().is_some() && terminal.screen().screen().to_text().contains("TVISION_WIDGET") {
            break;
        }
        assert!(Instant::now() < deadline, "терминал: {:?}\n{}", terminal.last_error(), terminal.screen().screen().to_text());
        std::thread::sleep(Duration::from_millis(2));
    }
    app.redraw();
    assert!(app.screen_text().contains("TVISION_WIDGET"));
    assert_eq!(app.find::<InteractiveTerminal>(id).unwrap().exit_status(), Some(0));
}
