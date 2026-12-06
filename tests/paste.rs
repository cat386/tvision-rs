use tvision::platform::ansi::{InputParser, Parsed};
use tvision::platform::{HeadlessBackend, RawEvent};
use tvision::*;

fn parse_chunks(bytes: &[u8], chunk_size: usize) -> Vec<RawEvent> {
    let mut parser = InputParser::new();
    let mut buffer = Vec::new();
    let mut events = Vec::new();
    for chunk in bytes.chunks(chunk_size) {
        buffer.extend_from_slice(chunk);
        loop {
            match parser.parse(&buffer) {
                Parsed::Event(event, used) => {
                    assert!(used > 0);
                    events.push(event);
                    buffer.drain(..used);
                }
                Parsed::Skip(used) => {
                    assert!(used > 0);
                    buffer.drain(..used);
                }
                Parsed::Incomplete => break,
            }
        }
    }
    assert!(buffer.is_empty());
    events
}

#[test]
fn bracketed_paste_is_one_event_at_every_chunk_boundary() {
    let text = "Привет\r\n\t世界\u{1b}[A\u{18}";
    let bytes = format!("\x1b[200~{text}\x1b[201~z");
    for size in 1..=bytes.len() {
        assert_eq!(
            parse_chunks(bytes.as_bytes(), size),
            vec![RawEvent::Paste(text.to_owned()), RawEvent::Key(KeyEvent::new(Key::Char('z'), Mods::NONE)),]
        );
    }
}

#[test]
fn paste_replaces_editor_selection_and_undo_restores_it() {
    let mut backend = HeadlessBackend::new(80, 25);
    backend.esc_budget = 0;
    backend.input.push_back(RawEvent::Paste("один\r\n\tдва".into()));
    let mut app = Program::new(Box::new(backend), None, None);
    let mut window = Window::new(Rect::new(0, 0, 50, 15), "Test", 0);
    let mut editor = Editor::new(Rect::new(1, 1, 49, 14), None, None, None);
    editor.set_text("before old after");
    editor.set_select(Pos::new(0, 7), Pos::new(0, 10));
    let id = window.add(editor);
    app.insert_window(window);
    app.focus(id);
    app.pump(&mut tvision::program::NoHandler);
    let editor = app.find_mut::<Editor>(id).unwrap();
    assert_eq!(editor.text(), "before один\n\tдва after");
    editor.undo();
    assert_eq!(editor.text(), "before old after");
    editor.redo();
    assert_eq!(editor.text(), "before один\n\tдва after");
}

#[test]
fn input_paste_respects_validator_and_max_length() {
    let mut input = InputLine::new(Rect::new(0, 0, 20, 1), 3).with_validator(FilterValidator::new("0123456789"));
    input.set_state(sf::FOCUSED, true);
    input.set_text("12");
    let mut ctx = Ctx::new();
    let mut event = Event::Paste("abc".into());
    input.handle_event(&mut event, &mut ctx);
    assert!(event.is_nothing());
    assert_eq!(input.text(), "12");
    input.handle_event(&mut Event::Paste("98765".into()), &mut ctx);
    assert_eq!(input.text(), "987");
    input.set_text("12");
    input.handle_event(&mut Event::Paste("\r\n\t\u{1b}\u{7f}".into()), &mut ctx);
    assert_eq!(input.text(), "12");
}

#[test]
fn empty_and_large_pastes_do_not_leak_commands() {
    assert_eq!(parse_chunks(b"\x1b[200~\x1b[201~", 1), vec![RawEvent::Paste(String::new())]);
    let text = "я".repeat(16_384);
    let bytes = format!("\x1b[200~{text}\x1b[201~");
    assert_eq!(parse_chunks(bytes.as_bytes(), 1024), vec![RawEvent::Paste(text)]);
    let bytes = format!("\x1b[200~{}\x18\x1b[201~x", "a".repeat(4 * 1024 * 1024 + 1));
    assert_eq!(parse_chunks(bytes.as_bytes(), 1024), vec![RawEvent::Key(KeyEvent::new(Key::Char('x'), Mods::NONE))]);
}

#[test]
fn invalid_utf8_is_replaced_and_a_second_paste_is_independent() {
    assert_eq!(
        parse_chunks(b"\x1b[200~\xff\x1b[201~\x1b[200~ok\x1b[201~", 1),
        vec![RawEvent::Paste("\u{fffd}".into()), RawEvent::Paste("ok".into())]
    );
}

#[test]
fn clipboard_shortcut_still_pastes_a_block_with_one_undo() {
    let mut backend = HeadlessBackend::new(80, 25);
    backend.esc_budget = 0;
    backend.push_key(KeyEvent::new(Key::Ins, Mods::SHIFT));
    let mut app = Program::new(Box::new(backend), None, None);
    app.ctx.clipboard.set("one\ntwo");
    let mut window = Window::new(Rect::new(0, 0, 50, 15), "Test", 0);
    let id = window.add(Editor::new(Rect::new(1, 1, 49, 14), None, None, None));
    app.insert_window(window);
    app.focus(id);
    app.pump(&mut tvision::program::NoHandler);
    let editor = app.find_mut::<Editor>(id).unwrap();
    assert_eq!(editor.text(), "one\ntwo");
    editor.undo();
    assert_eq!(editor.text(), "");
}

#[test]
fn only_list_combo_accepts_only_existing_items_on_paste() {
    let mut backend = HeadlessBackend::new(80, 25);
    backend.esc_budget = 0;
    let mut app = Program::new(Box::new(backend), None, None);
    let mut window = Window::new(Rect::new(0, 0, 50, 15), "Test", 0);
    let input = window.add(InputLine::new(Rect::new(2, 2, 20, 3), 30));
    window.add(Combo::new(Rect::new(20, 2, 21, 3), input, cbx::ONLY_LIST, &["one", "two"]));
    app.insert_window(window);
    app.focus(input);
    app.put_event(Event::Paste("TWO".into()));
    app.pump(&mut tvision::program::NoHandler);
    assert_eq!(app.find::<InputLine>(input).unwrap().text(), "two");
    app.put_event(Event::Paste("invalid".into()));
    app.pump(&mut tvision::program::NoHandler);
    assert_eq!(app.find::<InputLine>(input).unwrap().text(), "two");
}

#[test]
fn table_paste_starts_cell_edit_without_treating_newline_as_enter() {
    let model = VecTableModel::new(&["Value"], vec![vec!["old".into()]]).editable(true);
    let mut table = Table::new(Rect::new(0, 0, 30, 8), Box::new(model), None, None).editable(true);
    table.set_state(sf::FOCUSED, true);
    let mut ctx = Ctx::new();
    let mut paste = Event::Paste("new\r\nvalue".into());
    table.handle_event(&mut paste, &mut ctx);
    assert!(paste.is_nothing());
    assert!(table.is_editing());
    assert_eq!(table.model().cell(0, 0), "old");
    table.handle_event(&mut Event::KeyDown(kb::ENTER), &mut ctx);
    assert_eq!(table.model().cell(0, 0), "newvalue");
}
