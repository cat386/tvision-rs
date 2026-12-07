use tvision::color::*;
use tvision::platform::ansi::push_sgr;

#[test]
fn rgb_channels_mix_with_legacy_colors_and_pairs() {
    let a = rgb(0x123456, 0xABCDEF);
    assert_eq!(fg_rgb(a, &VGA_RGB), 0x123456);
    assert_eq!(bg_rgb(a, &VGA_RGB), 0xABCDEF);
    let b = with_bg256(a, 42);
    assert_eq!(fg_rgb(b, &VGA_RGB), 0x123456);
    assert_eq!(bg256(b), 42);
    assert!(!is_bg_rgb(b));
    let c = with_fore(a, 12);
    assert_eq!(fore(c), 12);
    assert_eq!(bg_rgb(c, &VGA_RGB), 0xABCDEF);
    assert_eq!(unpair(pair(a, b)), (a, b));
    assert_eq!(with_fore(with_back(a, 1), 15), 0x1F);
    assert_eq!(fg_rgb(shade_bg(with_back(a, 1)), &VGA_RGB), 0x123456);
    assert_eq!(back(shade_bg(with_back(a, 1))), 9);
    assert_eq!(unpair(0x7470), (0x70, 0x74));
    assert_eq!(attr256(214, 17), 0x0300_0000 | 214 << 8 | 17 << 16 | xterm_to_bios(214) as Attr | (xterm_to_bios(17) as Attr) << 4);
}

#[test]
fn sgr_truecolor_and_fallbacks() {
    let a = rgb(0x123456, 0xABCDEF);
    let mut out = String::new();
    push_sgr(&mut out, a, ColorMode::TrueColor);
    assert!(out.contains("38;2;18;52;86"));
    assert!(out.contains("48;2;171;205;239"));
    out.clear();
    push_sgr(&mut out, a, ColorMode::Xterm256);
    assert!(!out.contains(";2;"));
    assert!(out.contains(&format!("38;5;{}", rgb_to_xterm(0x123456))));
    out.clear();
    push_sgr(&mut out, a, ColorMode::Ansi16);
    assert!(!out.contains(";5;") && !out.contains(";2;"));
}

#[test]
fn theme_and_detection_keep_rgb() {
    let a = tvision::theme::attr_from_text("#123456/#abcdef").unwrap();
    assert_eq!(tvision::theme::attr_to_text(a), "#123456/#abcdef");
    assert_eq!(color_mode_from("", "truecolor", "xterm", false, ""), ColorMode::TrueColor);
    assert_eq!(color_mode_from("256", "truecolor", "xterm", false, ""), ColorMode::Xterm256);
    assert_eq!(color_mode_from("16", "truecolor", "xterm", false, ""), ColorMode::Ansi16);
}

#[test]
fn palette_value_and_svg_keep_full_rgb() {
    use tvision::*;
    let a = rgb(0x123456, 0xABCDEF);
    let mut theme = tvision::theme::Theme::builtin(tvision::theme::Base::Classic);
    theme.set(1, a);
    let loaded = tvision::theme::Theme::parse(&theme.to_text()).unwrap();
    assert_eq!(loaded.palette, theme.palette);
    let mut dialog = ColorDialog::new(&[a], Vec::new());
    let value = dialog.get_data();
    dialog.set_data(&value);
    assert_eq!(dialog.palette, vec![a]);
    let mut screen = ScreenBuffer::new(1, 1);
    *screen.get_mut(0, 0) = Cell::new('x', a);
    let svg = screen.to_svg();
    assert!(svg.contains("#123456") && svg.contains("#abcdef"));
}
