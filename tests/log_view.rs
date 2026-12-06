use std::time::UNIX_EPOCH;
use tvision::*;

fn log(max_entries: usize, max_bytes: usize) -> LogView {
    LogView::new(Rect::new(0, 0, 70, 12), None, None, max_entries, max_bytes)
}

#[test]
fn levels_and_case_insensitive_filter_keep_original_entries() {
    let mut log = log(20, 4096);
    assert!(log.push_at(UNIX_EPOCH, LogLevel::Info, "Запуск"));
    log.push(LogLevel::Warning, "ТАЙМАУТ подключения");
    log.push(LogLevel::Error, "Ошибка подключения");
    assert_eq!((log.len(), log.visible_len()), (3, 3));
    log.set_min_level(LogLevel::Warning);
    assert_eq!(log.visible_len(), 2);
    log.set_filter("таймаут");
    assert_eq!(log.visible_len(), 1);
    assert_eq!(log.entry(0).unwrap().level, LogLevel::Warning);
    log.set_filter("");
    log.set_min_level(LogLevel::Trace);
    assert_eq!(log.visible_len(), 3);
    assert_eq!(log.entry(0).unwrap().time, UNIX_EPOCH);
    assert_eq!(log.entry(0).unwrap().message, "Запуск");
}

#[test]
fn retention_limits_payload_and_count_and_rejects_oversized_entry() {
    let mut log = log(2, 6);
    log.push(LogLevel::Info, "abc");
    log.push(LogLevel::Error, "de");
    log.push(LogLevel::Warning, "fgh");
    assert_eq!((log.len(), log.retained_bytes()), (2, 5));
    assert_eq!(log.entry(0).unwrap().message, "de");
    assert!(!log.push(LogLevel::Info, "too long"));
    assert_eq!((log.len(), log.retained_bytes()), (2, 5));
    log.clear();
    assert!(log.is_empty());
    assert_eq!((log.visible_len(), log.retained_bytes()), (0, 0));
}

#[test]
fn filtering_and_eviction_keep_row_mapping_correct() {
    let mut log = log(3, 4096);
    log.set_min_level(LogLevel::Warning);
    log.push(LogLevel::Warning, "old warning");
    log.push(LogLevel::Info, "hidden");
    log.push(LogLevel::Error, "error");
    log.set_follow(false);
    log.table.set_cursor(1, 0);
    log.push(LogLevel::Warning, "new warning");
    assert_eq!(log.entry(log.table.cursor().0).unwrap().message, "error");
    assert_eq!(log.visible_len(), 2);
    assert_eq!(log.entry(0).unwrap().message, "error");
}

#[test]
fn navigation_pauses_follow_and_end_resumes_it() {
    let mut log = log(100, 4096);
    for i in 0..20 {
        log.push(LogLevel::Info, &format!("message {i}"));
    }
    assert_eq!(log.table.cursor().0, 19);
    log.set_state(sf::FOCUSED, true);
    let mut ctx = Ctx::new();
    log.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::Up, Mods::NONE)), &mut ctx);
    assert!(!log.follow());
    log.push(LogLevel::Error, "last");
    assert_eq!(log.table.cursor().0, 18);
    log.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::End, Mods::CTRL)), &mut ctx);
    assert!(log.follow());
    assert_eq!(log.table.cursor().0, 20);
    log.set_follow(false);
    log.push(LogLevel::Info, "later");
    assert_eq!(log.table.cursor().0, 20);
    log.set_follow(true);
    assert_eq!(log.table.cursor().0, 21);
}

#[test]
fn rendered_controls_are_escaped_but_source_message_is_preserved() {
    let mut log = log(10, 4096);
    let text = "строка\nвторая\t\x1b[31m\x07";
    log.push(LogLevel::Error, text);
    let shown = log.table.model().cell(0, 2);
    assert!(!shown.chars().any(char::is_control));
    assert!(shown.contains("\\n"));
    assert_eq!(log.entry(0).unwrap().message, text);
    assert!(!log.table.model().editable(0, 2));
    assert!(!log.table.model_mut().set_cell(0, 2, "bad"));
}

#[test]
fn selection_survives_eviction_and_horizontal_keys_do_not_resume_follow() {
    let mut log = log(3, 4096);
    for text in ["a", "b", "c"] {
        log.push(LogLevel::Info, text);
    }
    log.set_follow(false);
    log.table.select_rows(&[0, 2]);
    log.push(LogLevel::Info, "d");
    assert_eq!(log.table.selected_rows(), vec![1]);
    assert_eq!(log.entry(1).unwrap().message, "c");
    log.set_state(sf::FOCUSED, true);
    log.table.set_cursor(2, 0);
    log.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::End, Mods::NONE)), &mut Ctx::new());
    assert!(!log.follow());
}

#[test]
fn programmatic_updates_sync_scrollbars_and_render_filtered_entries() {
    let mut backend = tvision::platform::HeadlessBackend::new(80, 25);
    backend.esc_budget = 0;
    let mut app = Program::new(Box::new(backend), None, None);
    let mut window = Window::new(Rect::new(0, 0, 75, 20), "LogView", 0);
    let scrollbar = window.standard_scroll_bar(true);
    let log = window.add(LogView::new(Rect::new(1, 1, 73, 18), Some(scrollbar), None, 100, 4096));
    app.insert_window(window);
    app.group.call_on(log, &mut app.ctx, &mut |view, ctx| {
        let log = view.as_any_mut().downcast_mut::<LogView>().unwrap();
        log.push(LogLevel::Info, "hidden");
        log.push(LogLevel::Warning, "visible warning");
        log.push(LogLevel::Error, "visible error");
        log.set_min_level(LogLevel::Warning);
        log.sync(ctx);
    });
    app.redraw();
    assert_eq!(app.find::<ScrollBar>(scrollbar).unwrap().max, 1);
    let screen = app.screen_text();
    assert!(screen.contains("visible warning"));
    assert!(screen.contains("visible error"));
    assert!(!screen.contains("hidden"));
    app.find_mut::<LogView>(log).unwrap().clear();
    assert_eq!(app.find::<LogView>(log).unwrap().visible_len(), 0);
}

#[test]
fn byte_limit_counts_utf8_and_zero_limits_still_allow_one_small_entry() {
    let mut log = log(0, 0);
    assert!(log.push(LogLevel::Trace, "x"));
    assert!(!log.push(LogLevel::Error, "я"));
    assert_eq!(log.len(), 1);
    log.push(LogLevel::Debug, "y");
    assert_eq!(log.entry(0).unwrap().message, "y");
    assert!(log.entry(1).is_none());
}
