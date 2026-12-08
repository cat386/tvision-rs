//! Проверка публичных путей после разделения settings на приватные части.
use tvision::{
    settings::{
        available_themes, exe_dir, exe_relative, resolve_theme, settings_dialog, settings_dialog_with, standard_palette, theme_dirs, ColorChoice,
        LanguageChoice, Settings, WindowPlace, WindowsAtStart, FORMAT_VERSION, PATTERNS, SETTINGS_ENV,
    },
    Program,
};

#[test]
fn settings_public_paths_remain_available() {
    let _: fn(&mut Program, &mut Settings) -> bool = settings_dialog;
    let _ = (settings_dialog_with, available_themes, resolve_theme, standard_palette, theme_dirs, exe_dir, exe_relative);
    let _ = (FORMAT_VERSION, PATTERNS, SETTINGS_ENV);
    let _: Option<WindowPlace> = None;
    let settings =
        Settings { colors: ColorChoice::Colors16, language: LanguageChoice::Ru, windows_at_start: WindowsAtStart::Tile, ..Settings::default() };
    assert_eq!(Settings::parse(&settings.to_text()).unwrap(), settings);
}
