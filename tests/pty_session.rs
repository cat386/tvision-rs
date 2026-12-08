//! Проверки настоящих PTY/ConPTY без пользовательской консоли.

#![cfg(any(target_os = "linux", windows))]
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tvision::{
    pty::{PtyEvent, PtySession},
    Point,
};
static SERIAL: Mutex<()> = Mutex::new(());

fn collect(session: &mut PtySession) -> String {
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut output = Vec::new();
    loop {
        match session.try_recv() {
            Ok(PtyEvent::Output(bytes)) => output.extend(bytes),
            Ok(PtyEvent::Closed) => break,
            Ok(PtyEvent::Exit(_)) => {}
            Ok(PtyEvent::Error(e)) => panic!("{e}"),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        assert!(Instant::now() < deadline, "тайм-аут PTY: {}", String::from_utf8_lossy(&output));
        std::thread::sleep(Duration::from_millis(2));
    }
    String::from_utf8_lossy(&output).into_owned()
}

#[test]
fn native_process_has_tty_and_returns_output() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let mut session = PtySession::spawn("cmd.exe", &["/D", "/Q", "/c", "echo TVISION_NATIVE_OK"], Point::new(80, 24)).unwrap();
    #[cfg(target_os = "linux")]
    let mut session = PtySession::spawn("/bin/sh", &["-c", "test -t 0 && test -t 1 && printf TVISION_NATIVE_OK"], Point::new(80, 24)).unwrap();
    let output = collect(&mut session);
    assert!(output.contains("TVISION_NATIVE_OK"), "{output:?}");
}

#[test]
fn native_interactive_input_and_resize() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let mut session = PtySession::spawn("cmd.exe", &["/D", "/Q"], Point::new(80, 24)).unwrap();
    #[cfg(target_os = "linux")]
    let mut session = PtySession::spawn("/bin/sh", &["-c", "read line; printf 'GOT:%s\\n' \"$line\"; stty size"], Point::new(80, 24)).unwrap();
    session.resize(Point::new(100, 30)).unwrap();
    #[cfg(windows)]
    session.write_input(b"set /p TVISION_LINE=\r\nhello\r\necho GOT:%TVISION_LINE%\r\nexit\r\n").unwrap();
    #[cfg(target_os = "linux")]
    session.write_input(b"hello\n").unwrap();
    let output = collect(&mut session);
    assert!(output.contains("GOT:hello"), "{output:?}");
    #[cfg(target_os = "linux")]
    assert!(output.contains("30 100"), "{output:?}");
    assert_eq!(session.size(), Point::new(100, 30));
}

#[test]
fn closing_with_full_output_queue_does_not_deadlock() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let session =
        PtySession::spawn("cmd.exe", &["/D", "/Q", "/c", "for /L %i in (1,1,1000000) do @echo TVISION_FLOOD_1234567890"], Point::new(80, 24))
            .unwrap();
    #[cfg(target_os = "linux")]
    let session = PtySession::spawn("/bin/sh", &["-c", "while :; do printf 'TVISION_FLOOD_1234567890\\n'; done"], Point::new(80, 24)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    drop(session);
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn invalid_program_and_size_return_errors() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    assert!(PtySession::spawn("tvision_missing_program_86f9", &[], Point::new(80, 24)).is_err());
    assert!(PtySession::spawn("tvision_missing_program_86f9", &[], Point::new(0, 24)).is_err());
}

#[test]
fn closing_with_pending_input_does_not_deadlock() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let session =
        PtySession::spawn("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", "Start-Sleep -Seconds 30"], Point::new(80, 24)).unwrap();
    #[cfg(target_os = "linux")]
    let session = PtySession::spawn("/bin/sh", &["-c", "sleep 30"], Point::new(80, 24)).unwrap();
    let bytes = vec![b'x'; tvision::pty::MAX_INPUT_BYTES];
    for _ in 0..20 {
        if session.write_input(&bytes).is_err() {
            break;
        }
    }
    std::thread::sleep(Duration::from_millis(50));
    let start = Instant::now();
    drop(session);
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn closing_with_full_event_proxy_queue_does_not_deadlock() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    use tvision::{platform::HeadlessBackend, Event, Program};
    let app = Program::new(Box::new(HeadlessBackend::new(20, 5)), None, None);
    let proxy = app.event_proxy();
    for _ in 0..tvision::event_proxy::EVENT_PROXY_CAPACITY {
        proxy.send(Event::command_event(200)).unwrap();
    }
    #[cfg(windows)]
    let mut session = PtySession::spawn("cmd.exe", &["/D", "/Q", "/c", "echo TVISION_FULL_PROXY"], Point::new(80, 24)).unwrap();
    #[cfg(target_os = "linux")]
    let mut session = PtySession::spawn("/bin/sh", &["-c", "printf TVISION_FULL_PROXY"], Point::new(80, 24)).unwrap();
    session.set_event_proxy(proxy, 1);
    std::thread::sleep(Duration::from_millis(100));
    let start = Instant::now();
    drop(session);
    assert!(start.elapsed() < Duration::from_secs(5));
    drop(app);
}

#[test]
fn resizing_while_process_exits_preserves_output() {
    let _guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    let mut session = PtySession::spawn("cmd.exe", &["/D", "/Q", "/c", "echo TVISION_EXIT_RESIZE"], Point::new(80, 24)).unwrap();
    #[cfg(target_os = "linux")]
    let mut session = PtySession::spawn("/bin/sh", &["-c", "printf TVISION_EXIT_RESIZE"], Point::new(80, 24)).unwrap();
    for width in 80..100 {
        session.resize(Point::new(width, 24)).unwrap();
        session.try_wait().unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(collect(&mut session).contains("TVISION_EXIT_RESIZE"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while session.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn screen_and_session_reject_the_same_invalid_dimensions() {
    for size in [Point::new(0, 1), Point::new(1, -1), Point::new(1001, 1), Point::new(1, 1001), Point::new(1000, 101), Point::new(i32::MAX, i32::MAX)]
    {
        let screen = tvision::vt::TerminalScreen::new(size, 0).err().unwrap();
        let session = PtySession::spawn("tvision_missing_program_86f9", &[], size).err().unwrap();
        assert_eq!(screen.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(screen.kind(), session.kind());
        assert_eq!(screen.to_string(), session.to_string());
    }
    for size in [Point::new(1, 1), Point::new(1000, 100), Point::new(100, 1000)] {
        assert!(tvision::vt::TerminalScreen::new(size, 0).is_ok());
    }
}
