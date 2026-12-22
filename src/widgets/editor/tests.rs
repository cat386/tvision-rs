//! Тесты редактора.

use crate::geometry::Rect;

use super::buffer::{ef, Editor, Pos};

fn ed(text: &str) -> Editor {
    let mut e = Editor::new(Rect::new(0, 0, 20, 5), None, None, None);
    e.set_text(text);
    e
}

#[test]
fn grapheme_motion_selection_and_undo() {
    let mut e = ed("aе\u{301}👩🏽‍💻🇷🇺z");
    let mut p = Pos::new(0, 0);
    for col in [1, 3, 7, 9, 10] {
        p = e.char_right(p);
        assert_eq!(p.col, col);
    }
    assert_eq!(e.char_left(Pos::new(0, 7)).col, 3);
    assert_eq!(e.col_to_x(0, 7), 4);
    assert_eq!(e.x_to_col(0, 3), 3);
    e.set_select(Pos::new(0, 4), Pos::new(0, 6));
    assert_eq!(e.selected_text(), "👩🏽‍💻");
    e.delete_select();
    assert_eq!(e.text(), "aе\u{301}🇷🇺z");
    e.undo();
    assert_eq!(e.text(), "aе\u{301}👩🏽‍💻🇷🇺z");
    e.redo();
    assert_eq!(e.text(), "aе\u{301}🇷🇺z");
}

#[test]
fn undo_combining_insert_keeps_base() {
    let mut e = ed("ex");
    e.cur = Pos::new(0, 1);
    e.insert_text("\u{301}", false);
    assert_eq!(e.text(), "e\u{301}x");
    e.undo();
    assert_eq!(e.text(), "ex");
    e.redo();
    assert_eq!(e.text(), "e\u{301}x");
    assert_eq!(e.cursor().col, 2);
}

#[test]
fn overwrite_and_selected_combining_insert() {
    let mut e = ed("👩🏽‍💻x");
    e.overwrite = true;
    e.type_char('a');
    assert_eq!(e.text(), "ax");
    e.undo();
    assert_eq!(e.text(), "👩🏽‍💻x");
    e.redo();
    assert_eq!(e.text(), "ax");
    e.type_char('\u{301}');
    assert_eq!(e.text(), "a\u{301}x", "ударение не заменяет следующую графему");
    e.undo();
    assert_eq!(e.text(), "ax");
    e.insert_text("\u{308}", true);
    assert_eq!(e.selected_text(), "a\u{308}");
    e.delete_select();
    assert_eq!(e.text(), "x");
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

#[test]
fn line_width_cache_follows_every_edit() {
    // Кеш ширин строк должен совпадать с пересчётом после любых правок,
    // отмены и возврата (на нём держится полоса прокрутки).
    fn check(e: &Editor) {
        assert_eq!(e.widths.len(), e.lines.len());
        for l in 0..e.lines.len() {
            assert_eq!(e.widths[l], e.col_to_x(l, e.lines[l].len()), "строка {l}");
        }
        assert_eq!(e.max_width(), (0..e.lines.len()).map(|l| e.col_to_x(l, e.lines[l].len())).max().unwrap_or(0));
    }
    let pieces = ["a", "\t", "\n", "е\u{301}", "👩🏽‍💻", "🇷🇺", "x\ny\n", "\u{301}", "wide 漢字", "\r\n", ""];
    let mut e = ed("first\tline\nsecond 漢\n\nlast");
    check(&e);
    let mut seed = 12345u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n.max(1)
    };
    for step in 0..400 {
        let line = next(e.lines.len());
        let col = next(e.lines[line].len() + 1);
        match next(5) {
            0 | 1 => {
                e.set_select(Pos::new(line, col), Pos::new(line, col));
                e.insert_text(pieces[next(pieces.len())], false);
            }
            2 => {
                let l2 = (line + next(3)).min(e.lines.len() - 1);
                let c2 = next(e.lines[l2].len() + 1);
                e.set_select(Pos::new(line, col), Pos::new(l2, c2));
                e.delete_select();
            }
            3 => e.undo(),
            _ => e.redo(),
        }
        check(&e);
        if step % 100 == 99 {
            e.set_text(&e.text());
            check(&e);
        }
    }
}
#[test]
fn tab_width_updates_coordinates_and_cached_width_without_editing() {
    let mut editor = Editor::new(Rect::new(0, 0, 80, 20), None, None, None);
    editor.set_text("界\tX\nregular");
    let revision = editor.revision();
    assert_eq!(editor.col_to_x(0, 2), 8);
    editor.set_tab_width(3);
    assert_eq!(editor.col_to_x(0, 2), 3);
    assert_eq!(editor.x_to_col(0, 2), 1);
    assert_eq!(editor.x_to_col(0, 3), 2);
    assert_eq!(editor.widths, [4, 7]);
    editor.set_tab_width(99);
    assert_eq!(editor.widths, [17, 7]);
    editor.set_tab_width(0);
    assert_eq!(editor.tab_width(), 1);
    assert_eq!(editor.text(), "界\tX\nregular");
    assert_eq!(editor.revision(), revision);
    assert!(!editor.modified);
}
