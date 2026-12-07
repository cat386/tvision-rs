//! Сквозные проверки графем: модель → экран → ANSI/SVG, включая обрезку.

use tvision::platform::{ansi::AnsiWriter, HeadlessBackend};
use tvision::view::CommandSet;
use tvision::*;

#[test]
fn screen_preserves_clusters_and_repaints_combining_change() {
    let mut screen = ScreenBuffer::new(12, 1);
    let commands = CommandSet::default();
    let mut dc = DrawCtx::new(&mut screen, &[], &commands);
    assert_eq!(dc.write_str(0, 0, "е\u{301}👩🏽‍💻🇷🇺1️⃣", 7), 7);
    assert_eq!(dc.write_str(1, 0, "👩🏽‍💻", 7), 2, "повтор поверх широкого символа");
    assert!(screen.to_text().starts_with("е\u{301}👩🏽‍💻🇷🇺1️⃣"));
    assert!(screen.get(2, 0).is_wide_tail());
    let mut writer = AnsiWriter::new();
    let first = writer.render(&screen, None, false);
    assert!(first.contains("е\u{301}👩🏽‍💻🇷🇺1️⃣"));
    let svg = screen.to_svg();
    assert!(svg.contains(">е\u{301}</text>"));
    assert!(svg.contains(">👩🏽‍💻</text>"));
    *screen.get_mut(0, 0) = Cell::from_grapheme("е\u{308}", 7);
    let diff = writer.render(&screen, None, false);
    assert!(diff.contains("е\u{308}"));
    assert!(!diff.contains("👩🏽‍💻"), "неизменённая графема не перерисовывается");
}

#[test]
fn clipping_does_not_split_clusters() {
    let mut b = DrawBuffer::new(3);
    assert_eq!(b.move_str_limited(0, "a👩🏽‍💻", 7, 2), 1);
    assert!(b.cells.iter().all(|c| c.grapheme.is_none()));
    assert_eq!(tvision::text::truncate_width("е\u{301}👩🏽‍💻x", 2), "е\u{301}");
    let mut screen = ScreenBuffer::new(5, 1);
    let commands = CommandSet::default();
    DrawCtx::new(&mut screen, &[], &commands).write_str(0, 0, "🇷🇺", 7);
    assert_eq!(screen.crop(Rect::new(0, 0, 1, 1)).to_text(), " ");
    assert_eq!(screen.crop(Rect::new(1, 0, 2, 1)).to_text(), " ");
    assert_eq!(screen.crop(Rect::new(0, 0, 2, 1)).to_text(), "🇷🇺");
    b.move_cstr(0, "~е~\u{301}", 0x7470);
    assert_eq!(b.cells[0].grapheme.as_deref(), Some("е\u{301}"));
    assert_eq!(b.cells[0].attr, 0x74);
}

#[test]
fn editor_keys_and_password_render_whole_graphemes() {
    let mut app = Program::new(Box::new(HeadlessBackend::new(40, 10)), None, None);
    let mut w = Window::new(Rect::new(0, 0, 38, 9), "Unicode", 1);
    let mut editor = Editor::new(Rect::new(1, 1, 30, 3), None, None, None);
    editor.set_text("е\u{301}👩🏽‍💻🇷🇺");
    let id = w.add(editor);
    w.select(id);
    app.insert_window(w);
    app.redraw();
    assert!(app.screen_text().contains("е\u{301}👩🏽‍💻🇷🇺"));
    for key in [Key::End, Key::Backspace, Key::Left] {
        app.put_event(Event::KeyDown(KeyEvent::new(key, Mods::NONE)));
        app.pump(&mut tvision::program::NoHandler);
    }
    let editor = app.find::<Editor>(id).unwrap();
    assert_eq!(editor.text(), "е\u{301}👩🏽‍💻");
    assert_eq!(editor.cursor(), tvision::widgets::editor::Pos::new(0, 2));
    let mut password = InputLine::new(Rect::new(1, 4, 25, 5), 30).password();
    password.set_text("е\u{301}👩🏽‍💻");
    let mut screen = ScreenBuffer::new(30, 1);
    let commands = CommandSet::default();
    password.draw(&mut DrawCtx::new(&mut screen, &[7; 256], &commands));
    assert_eq!(screen.to_text().matches('•').count(), 2);
    assert!(!screen.to_text().contains('е'));
}
