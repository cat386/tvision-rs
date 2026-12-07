//! cargo run --example editor_syntax — подсветка Rust и диапазон диагностики.

use tvision::*;

struct App {
    editor: ViewId,
    status: ViewId,
}
impl AppHandler for App {
    fn idle(&mut self, app: &mut Program) {
        let text = app
            .find::<Editor>(self.editor)
            .and_then(|e| e.diagnostic_at(e.cursor()))
            .map(|d| d.message.clone())
            .unwrap_or_else(|| "← →, Shift+стрелки; Ctrl+Z — отмена; Alt+X — выход".into());
        if let Some(status) = app.find_mut::<StaticText>(self.status) {
            status.text = text;
        }
    }
}

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let mut w = Window::new(Rect::new(1, 1, 78, 23), "Editor: Rust и диагностика", 1);
    let mut editor = Editor::new(Rect::default(), None, None, None);
    editor.set_text("// Измените строку — прежняя диагностика будет сброшена.\nfn main() {\n    let answer: u32 = \"три\";\n    println!(\"{}\", answer);\n}\n\n/* Многострочный\n   /* вложенный */ комментарий. */\nlet raw = r#\"// это строка\"#;");
    editor.set_highlighter(RustHighlighter);
    // В приложении эти диапазоны поступают от компилятора/анализатора.
    editor.set_diagnostics_for(
        editor.revision(),
        vec![Diagnostic::new(Pos::new(2, 22), Pos::new(2, 27), DiagnosticSeverity::Error, "Ожидалось u32, найден &str.")],
    );
    let editor = w.add(editor);
    let status = w.add(StaticText::new(Rect::default(), "Красное подчёркивание — диагностика; наведите курсор на строку."));
    w.set_layout(tvision::layout::VBox::new().add(tvision::layout::item(editor).stretch(1)).add(status));
    w.select(editor);
    app.insert_window(w);
    app.run(&mut App { editor, status });
    Ok(())
}
