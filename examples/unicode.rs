//! Графемы в Editor и InputLine: cargo run --example unicode.

use tvision::layout::{item, VBox};
use tvision::program::NoHandler;
use tvision::*;

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut w = Window::new(Rect::new(1, 1, 78, 23), "Unicode-графемы", 1);
    let hint = w.add(StaticText::new(Rect::default(), "← →, Shift+← →, Del, Backspace; Tab — другое поле"));
    let mut input = InputLine::new(Rect::default(), 200);
    input.set_text("е\u{301}  👩🏽‍💻  🇷🇺  1️⃣");
    input.select_all(false);
    let input = w.add(input);
    let mut editor = Editor::new(Rect::default(), None, None, None);
    editor.set_text("Буква с ударением: е\u{301}\nEmoji с модификатором и ZWJ: 👩🏽‍💻\nФлаги: 🇷🇺 🇯🇵\nKeycap: 1️⃣ 2️⃣\nХангыль: 각\n\nУдаление и выделение работают с целой графемой.\nCtrl+Z — отмена; Ctrl+Shift+Z — повтор.");
    let editor = w.add(editor);
    w.set_layout(VBox::new().spacing(1).add(hint).add(input).add(item(editor).stretch(1)));
    w.select(editor);
    app.insert_window(w);
    app.run(&mut NoHandler);
    Ok(())
}
