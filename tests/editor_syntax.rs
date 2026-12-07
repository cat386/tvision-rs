//! Подсветка и диагностика используют координаты кодовых точек Editor.

use tvision::*;

#[test]
fn rust_keywords_strings_and_multiline_comments() {
    let mut editor = Editor::new(Rect::new(0, 0, 40, 8), None, None, None);
    editor.set_text("fn main() {\n/* начало\n/* вложенный */ конец */ let x = r#\"// текст\"#;\n}");
    editor.set_highlighter(RustHighlighter);
    assert_eq!(editor.syntax_line(0)[0].kind, SyntaxKind::Keyword);
    assert!(editor.syntax_line(1).iter().all(|s| s.kind == SyntaxKind::Comment));
    let spans = editor.syntax_line(2);
    assert!(spans.iter().any(|s| s.kind == SyntaxKind::Keyword));
    assert!(spans.iter().any(|s| s.kind == SyntaxKind::String));
    editor.set_select(Pos::new(1, 0), Pos::new(2, 0));
    editor.insert_text("", false);
    assert!(editor.syntax_line(1).iter().any(|s| s.kind == SyntaxKind::Keyword));
}

#[test]
fn stale_diagnostics_are_rejected_and_edits_clear_them() {
    let mut editor = Editor::new(Rect::new(0, 0, 40, 8), None, None, None);
    editor.set_text("е\u{301} x");
    let revision = editor.revision();
    let diagnostic = Diagnostic::new(Pos::new(0, 1), Pos::new(0, 2), DiagnosticSeverity::Error, "Ошибка");
    assert!(editor.set_diagnostics_for(revision, vec![diagnostic.clone()]));
    assert_eq!(editor.diagnostics()[0].start, Pos::new(0, 0));
    assert_eq!(editor.diagnostic_at(Pos::new(0, 0)).unwrap().message, "Ошибка");
    editor.insert_text("a", false);
    assert!(editor.diagnostics().is_empty());
    assert!(!editor.set_diagnostics_for(revision, vec![diagnostic]));
    assert!(editor.diagnostics().is_empty());
}

#[test]
fn selection_wins_over_syntax_and_keeps_diagnostic_underline() {
    use tvision::view::CommandSet;
    let mut editor = Editor::new(Rect::new(0, 0, 20, 2), None, None, None);
    editor.set_text("let x = 1;");
    editor.set_highlighter(RustHighlighter);
    editor.set_diagnostics_for(editor.revision(), vec![Diagnostic::new(Pos::new(0, 0), Pos::new(0, 3), DiagnosticSeverity::Error, "Проверка")]);
    let mut screen = ScreenBuffer::new(20, 2);
    let commands = CommandSet::default();
    let palette: Vec<_> = (0..256).map(|i| i as Attr).collect();
    editor.draw(&mut DrawCtx::new(&mut screen, &palette, &commands));
    assert!(screen.get(0, 0).attr & tvision::color::UNDERLINE != 0);
    let mut writer = tvision::platform::ansi::AnsiWriter::new();
    assert!(writer.render(&screen, None, false).contains("\x1b[0;4;"));
    assert!(screen.to_svg().contains("text-decoration=\"underline\""));
    editor.set_select(Pos::new(0, 0), Pos::new(0, 3));
    let selected = DrawCtx::new(&mut screen, &palette, &commands).sub_root(Rect::new(0, 0, 20, 2), editor.palette).color(2);
    let mut root = DrawCtx::new(&mut screen, &palette, &commands);
    editor.draw(&mut root.sub_root(Rect::new(0, 0, 20, 2), editor.palette));
    assert_eq!(screen.get(0, 0).attr, selected | tvision::color::UNDERLINE);
}

#[test]
fn cache_reuses_unchanged_lines_and_repairs_multiline_state() {
    use std::{cell::Cell as Counter, rc::Rc};
    struct Count(Rc<Counter<usize>>);
    impl SyntaxHighlighter for Count {
        fn highlight_line(&self, line: &str, state: u32) -> HighlightLine {
            self.0.set(self.0.get() + 1);
            RustHighlighter.highlight_line(line, state)
        }
    }
    let calls = Rc::new(Counter::new(0));
    let mut editor = Editor::new(Rect::new(0, 0, 20, 4), None, None, None);
    editor.set_text("let a = 1;\n/*\nlet b = 2;\n*/");
    editor.set_highlighter(Count(calls.clone()));
    editor.syntax_line(3);
    assert_eq!(calls.get(), 4);
    editor.syntax_line(2);
    assert_eq!(calls.get(), 4);
    editor.set_select(Pos::new(1, 0), Pos::new(1, 2));
    editor.insert_text("//", false);
    assert!(editor.syntax_line(2).iter().any(|s| s.kind == SyntaxKind::Keyword));
    assert_eq!(calls.get(), 7, "первая неизменённая строка не пересчитывается");
    editor.undo();
    assert!(editor.syntax_line(2).iter().all(|s| s.kind == SyntaxKind::Comment));
}
