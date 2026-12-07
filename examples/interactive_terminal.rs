//! Оболочка в окне: cargo run --example interactive_terminal.
use tvision::{program::NoHandler, pty::PtySession, *};

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    #[cfg(windows)]
    let shell = std::env::var_os("COMSPEC").unwrap_or_else(|| "cmd.exe".into());
    #[cfg(not(windows))]
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let session = PtySession::spawn(shell, &[], Point::new(80, 24))?;
    let terminal = InteractiveTerminal::new(Rect::default(), session, app.event_proxy())?;
    let mut window = Window::new(Rect::new(0, 0, 82, 26), "Интерактивная оболочка", 1);
    let id = window.add(terminal);
    window.set_layout(layout::VBox::new().add(layout::item(id).stretch(1)));
    app.insert_window(window);
    app.run(&mut NoHandler);
    Ok(())
}
