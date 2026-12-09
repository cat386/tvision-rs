use tvision::{color::*, vt::TerminalScreen, Point};

#[test]
fn fragmented_utf8_graphemes_cursor_and_rgb() {
    let mut terminal = TerminalScreen::new(Point::new(20, 4), 10).unwrap();
    for byte in "е\u{301}👩🏽‍💻🇷🇺".as_bytes() {
        terminal.feed(&[*byte]);
    }
    assert!(terminal.screen().to_text().starts_with("е\u{301}👩🏽‍💻🇷🇺"));
    assert_eq!(terminal.cursor(), Point::new(5, 0));
    terminal.feed(b"\x1b[2;3H\x1b[38;2;18;52;86mX");
    assert_eq!(terminal.screen().get(2, 1).ch, 'X');
    assert_eq!(fg_rgb(terminal.screen().get(2, 1).attr, &VGA_RGB), 0x123456);
    terminal.feed(b"\x1b[6n");
    assert_eq!(terminal.take_replies(), vec![b"\x1b[2;4R".to_vec()]);
}

#[test]
fn alternate_screen_scrollback_and_resize() {
    let mut terminal = TerminalScreen::new(Point::new(8, 2), 2).unwrap();
    terminal.feed(b"one\r\ntwo\r\nthree\r\nfour");
    assert_eq!(terminal.scrollback_len(), 2);
    assert!(terminal.screen().to_text().contains("four"));
    let primary = terminal.screen().clone();
    terminal.feed(b"\x1b[?1049hALT");
    assert!(terminal.screen().to_text().starts_with("ALT"));
    terminal.feed(b"\x1b[?1049l");
    assert_eq!(terminal.screen(), &primary);
    terminal.resize(Point::new(12, 3)).unwrap();
    assert_eq!(terminal.screen().width, 12);
    assert!(terminal.screen().to_text().contains("four"));
}

#[test]
fn escape_strings_do_not_reach_host_or_grow_buffers() {
    let mut terminal = TerminalScreen::new(Point::new(10, 2), 2).unwrap();
    terminal.feed(b"a\x1b]52;c;");
    for _ in 0..100 {
        terminal.feed(&[b'x'; 1024]);
    }
    terminal.feed(b"\x1b\\b\x1b[999999999999999999999Cz");
    assert!(terminal.screen().to_text().starts_with("ab"));
    assert!(!terminal.screen().to_text().contains('x'));
    terminal.feed(b"\x1b[?2004h\x1b[?1h");
    assert!(terminal.bracketed_paste());
    assert!(terminal.application_cursor());
}

#[test]
fn backspace_at_origin_wide_editing_and_style_export() {
    let mut terminal = TerminalScreen::new(Point::new(8, 2), 2).unwrap();
    terminal.feed(b"\x08X");
    assert_eq!(terminal.screen().get(0, 0).ch, 'X');
    terminal.feed("\r界a\r\x1b[P".as_bytes());
    assert!(!terminal.screen().get(0, 0).is_wide_tail());
    terminal.feed(b"\r\x1b[1;3;4mS");
    let attr = terminal.screen().get(0, 0).attr;
    assert_ne!(attr & BOLD, 0);
    assert_ne!(attr & ITALIC, 0);
    assert_ne!(attr & UNDERLINE, 0);
    let svg = terminal.screen().to_svg();
    assert!(svg.contains("font-weight=\"bold\""));
    assert!(svg.contains("font-style=\"italic\""));
}

#[test]
fn arbitrary_fragmented_bytes_keep_cursor_and_buffer_bounded() {
    let mut terminal = TerminalScreen::new(Point::new(13, 5), 3).unwrap();
    let mut random = 0x386_u32;
    for _ in 0..20000 {
        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
        terminal.feed(&[(random >> 24) as u8]);
        let p = terminal.cursor();
        assert!((0..13).contains(&p.x) && (0..5).contains(&p.y));
        assert_eq!(terminal.screen().cells.len(), 65);
        assert!(terminal.scrollback_len() <= 3);
        terminal.take_replies();
    }
}

#[test]
fn colon_rgb_does_not_consume_following_attributes() {
    let mut terminal = TerminalScreen::new(Point::new(8, 2), 0).unwrap();
    terminal.feed(b"\x1b[38:2:18:52:86;1mA\x1b[48:2::1:2:3;3mB");
    let a = terminal.screen().get(0, 0).attr;
    let b = terminal.screen().get(1, 0).attr;
    assert_eq!(fg_rgb(a, &VGA_RGB), 0x123456);
    assert_ne!(a & BOLD, 0);
    assert_eq!(bg_rgb(b, &VGA_RGB), 0x010203);
    assert_ne!(b & ITALIC, 0);
}

#[test]
fn keyboard_encodes_control_alt_and_application_arrows() {
    use tvision::{vt::encode_key, Key, KeyEvent, Mods};
    assert_eq!(encode_key(KeyEvent::new(Key::Up, Mods::default()), true), b"\x1bOA");
    assert_eq!(encode_key(KeyEvent::new(Key::Char('c'), Mods { ctrl: true, ..Mods::default() }), false), b"\x03");
    assert_eq!(encode_key(KeyEvent::new(Key::Char('я'), Mods { alt: true, ..Mods::default() }), false), "\x1bя".as_bytes());
    assert_eq!(encode_key(KeyEvent::new(Key::Tab, Mods::default()), false), b"\t");
}

#[test]
fn csi_buffer_and_cluster_scratch_do_not_leak_between_sequences() {
    // Параметры CSI копятся в переиспользуемом буфере: следующая
    // последовательность не должна видеть хвост предыдущей.
    let mut terminal = TerminalScreen::new(Point::new(20, 3), 0).unwrap();
    terminal.feed(b"\x1b[1;3;38;5;200mA\x1b[mB\x1b[3;5HC");
    let a = terminal.screen().get(0, 0).attr;
    let b = terminal.screen().get(1, 0).attr;
    assert_ne!(a & BOLD, 0);
    assert_ne!(a & ITALIC, 0);
    assert_eq!(b & (BOLD | ITALIC), 0);
    assert_eq!(terminal.screen().get(4, 2).ch, 'C');
    // Больше 32 параметров: лишние отбрасываются, как раньше.
    let mut many = b"\x1b[".to_vec();
    for _ in 0..40 {
        many.extend_from_slice(b"0;");
    }
    many.extend_from_slice(b"1mD");
    terminal.feed(&many);
    assert_eq!(terminal.screen().get(5, 2).ch, 'D');
    assert_eq!(terminal.screen().get(5, 2).attr & BOLD, 0);
    // Черновик графемы: две составные графемы подряд не смешиваются.
    terminal.feed("\x1b[1;1He\u{301}\u{302}x\u{301}".as_bytes());
    assert_eq!(terminal.screen().get(0, 0).grapheme.as_deref(), Some("e\u{301}\u{302}"));
    assert_eq!(terminal.screen().get(1, 0).grapheme.as_deref(), Some("x\u{301}"));
}
