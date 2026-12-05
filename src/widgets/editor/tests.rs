//! Тесты редактора.

use crate::geometry::Rect;

use super::buffer::{ef, Editor, Pos};

fn ed(text: &str) -> Editor {
    let mut e = Editor::new(Rect::new(0, 0, 20, 5), None, None, None);
    e.set_text(text);
    e
}

#[test]
fn insert_delete_undo() {
    let mut e = ed("hello\nworld");
    e.cur = Pos::new(0, 5);
    for c in " there".chars() {
        e.type_char(c);
    }
    assert_eq!(e.text(), "hello there\nworld");
    // Набор подряд — одна запись отмены.
    e.undo();
    assert_eq!(e.text(), "hello\nworld");
    e.redo();
    assert_eq!(e.text(), "hello there\nworld");
    e.set_select(Pos::new(0, 5), Pos::new(1, 2));
    e.delete_select();
    assert_eq!(e.text(), "hellorld");
    e.undo();
    assert_eq!(e.text(), "hello there\nworld");
}

#[test]
fn newline_autoindent() {
    let mut e = ed("    abc");
    e.cur = Pos::new(0, 7);
    e.new_line();
    assert_eq!(e.text(), "    abc\n    ");
    assert_eq!(e.cursor(), Pos::new(1, 4));
}

#[test]
fn tabs_and_columns() {
    let e = ed("a\tb");
    assert_eq!(e.col_to_x(0, 2), 8);
    assert_eq!(e.x_to_col(0, 5), 1);
    assert_eq!(e.x_to_col(0, 8), 2);
}

#[test]
fn search_options() {
    let mut e = ed("Foo foobar foo");
    assert!(e.search("foo", 0));
    assert_eq!(e.selection(), Some((Pos::new(0, 0), Pos::new(0, 3))));
    assert!(e.search("foo", ef::CASE_SENSITIVE));
    assert_eq!(e.selection(), Some((Pos::new(0, 4), Pos::new(0, 7))));
    assert!(e.search("foo", ef::CASE_SENSITIVE | ef::WHOLE_WORDS_ONLY));
    assert_eq!(e.selection(), Some((Pos::new(0, 11), Pos::new(0, 14))));
    assert!(!e.search("foo", 0));
}

#[test]
fn words() {
    let e = ed("one two  three");
    assert_eq!(e.next_word(Pos::new(0, 0)), Pos::new(0, 4));
    assert_eq!(e.prev_word(Pos::new(0, 9)), Pos::new(0, 4));
}
