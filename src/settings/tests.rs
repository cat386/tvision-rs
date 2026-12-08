use super::*;
use crate::platform::HeadlessBackend;

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tvision-settings-{}-{}", std::process::id(), name))
}

#[test]
fn default_path_is_next_to_exe() {
    let p = Settings::default_path();
    if std::env::var(SETTINGS_ENV).is_err() {
        assert_eq!(p.parent(), exe_dir().as_deref());
        assert!(p.file_name().unwrap().to_string_lossy().ends_with(".settings.json"));
    }
}

#[test]
fn roundtrip_file() {
    let mut s = Settings {
        theme: "builtin:classic".into(),
        colors: ColorChoice::Colors16,
        pattern: '▒',
        language: LanguageChoice::Ru,
        windows_at_start: WindowsAtStart::Tile,
        tile_columns_first: true,
        reverse_buttons: true,
        double_click_ms: 600,
        windows: vec![WindowPlace { key: "1".into(), bounds: Rect::new(1, 2, 40, 12), zoomed: true }],
        extra: Vec::new(),
    };
    s.set("последний файл", Json::from_str("a.txt"));
    let p = tmp("rt").join("app.settings.json");
    s.save(&p).unwrap();
    assert_eq!(Settings::load(&p).unwrap(), s);
    assert_eq!(Settings::load(&p).unwrap().get("последний файл").and_then(Json::as_str), Some("a.txt"));
    // Испорченный файл и неизвестные значения — по умолчанию.
    std::fs::write(&p, "{").unwrap();
    assert!(Settings::load(&p).is_err());
    assert_eq!(Settings::load_or_default(&p), Settings::default());
    let odd =
        Settings::parse(r#"{"colors": "1024", "pattern": "", "double_click_ms": 1, "windows": [{"key": "x", "bounds": [5, 5, 1, 1]}]}"#).unwrap();
    assert_eq!(odd.colors, ColorChoice::Auto);
    assert_eq!(odd.pattern, '░');
    assert_eq!(odd.double_click_ms, 50);
    assert!(odd.windows.is_empty());
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
}

#[test]
fn apply_sets_everything() {
    let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
    let s = Settings {
        theme: "builtin:classic".into(),
        pattern: '▓',
        reverse_buttons: true,
        double_click_ms: 700,
        tile_columns_first: true,
        ..Settings::default()
    };
    s.apply(&mut app).unwrap();
    assert_eq!(app.palette, palettes::APP_COLOR.to_vec());
    assert_eq!(app.desktop().pattern(), '▓');
    assert!(app.reverse_buttons && app.desktop().tile_columns_first);
    assert_eq!(app.double_delay, Duration::from_millis(700));
    // Нечитаемая тема — стандартные цвета и ошибка.
    let bad = Settings { theme: "нет/такой.tvtheme".into(), ..Settings::default() };
    assert!(bad.apply(&mut app).is_err());
    assert_eq!(app.palette, standard_palette());
    locale::set_language(Language::En);
}

fn app_with_windows() -> Program {
    let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
    for (r, t, n) in [(Rect::new(0, 0, 30, 10), "Один", 1), (Rect::new(5, 5, 40, 15), "Два", 2), (Rect::new(10, 2, 50, 12), "Без номера", 0)]
    {
        let mut w = Window::new(r, t, n);
        w.group.vs.options |= crate::of::TILEABLE;
        app.insert_window(w);
    }
    app
}

#[test]
fn windows_remembered_and_restored() {
    let mut app = app_with_windows();
    // Переставим окна и распахнём второе.
    for v in app.desktop_mut().group.children.iter_mut() {
        if let Some(w) = v.as_window_mut() {
            if w.number == 1 {
                w.group.change_bounds(Rect::new(20, 3, 60, 13));
            } else if w.number == 2 {
                w.zoom(Point::new(80, 25));
            }
        }
    }
    let mut s = Settings::default();
    s.windows.push(WindowPlace { key: "закрытое".into(), bounds: Rect::new(0, 0, 20, 8), zoomed: false });
    s.capture_windows(&app);
    let keys: Vec<&str> = s.windows.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(keys, vec!["1", "2", "Без номера", "закрытое"]);
    assert_eq!(s.window("1").unwrap().bounds, Rect::new(20, 3, 60, 13));
    assert_eq!(s.window("2").unwrap(), &WindowPlace { key: "2".into(), bounds: Rect::new(5, 5, 40, 15), zoomed: true });

    // Новый запуск: окна на местах по умолчанию → на запомненные.
    let text = s.to_text();
    let s = Settings::parse(&text).unwrap();
    let mut app = app_with_windows();
    s.restore_windows(&mut app);
    let find = |app: &Program, n: i16| {
        app.desktop()
            .group
            .children
            .iter()
            .filter_map(|v| v.as_window())
            .find(|w| w.number == n)
            .map(|w| (w.group.vs.bounds(), w.is_zoomed(), w.normal_bounds()))
            .unwrap()
    };
    assert_eq!(find(&app, 1).0, Rect::new(20, 3, 60, 13));
    let (b, z, n) = find(&app, 2);
    assert!(z && b == Rect::new(0, 0, 80, 25) && n == Rect::new(5, 5, 40, 15), "{:?}", (b, z, n));

    // Окно, которое открывается позже, — тоже на своё место.
    let mut w = Window::new(Rect::new(0, 0, 30, 10), "Один", 1);
    assert!(s.place_window(&app, &mut w));
    assert_eq!(w.group.vs.bounds(), Rect::new(20, 3, 60, 13));
}

#[test]
fn restore_fits_smaller_screen() {
    let s = Settings { windows: vec![WindowPlace { key: "1".into(), bounds: Rect::new(100, 40, 200, 80), zoomed: false }], ..Settings::default() };
    let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
    let id = app.insert_window(Window::new(Rect::new(0, 0, 30, 10), "Один", 1));
    s.restore_windows(&mut app);
    let b = app.find::<Window>(id).unwrap().group.vs.bounds();
    assert_eq!(b, Rect::new(0, 0, 80, 25), "стол без меню и строки состояния — весь экран");
}

#[test]
fn cascade_and_tile_at_start() {
    let mut app = app_with_windows();
    Settings { windows_at_start: WindowsAtStart::Tile, ..Settings::default() }.restore_windows(&mut app);
    let total: i32 = app.desktop().group.children.iter().filter_map(|v| v.as_window()).map(|w| w.group.vs.size.x * w.group.vs.size.y).sum();
    assert_eq!(total, 80 * 25, "мозаика занимает весь стол");
}

#[test]
fn available_themes_has_builtins() {
    let t = available_themes(&[]);
    assert_eq!(t.len(), 4);
    assert_eq!(t[0].0, "builtin:classic");
    assert!(resolve_theme(&t[1].0).unwrap().is_some());
    assert!(resolve_theme("").unwrap().is_none());
    assert!(resolve_theme("builtin:нет").is_err());
}

fn dialog_app(keys: &[crate::KeyEvent]) -> Program {
    // Диалог должен помещаться в обычный терминал 80 × 25.
    let mut b = HeadlessBackend::new(80, 25);
    for k in keys {
        b.push_key(*k);
    }
    Program::new(Box::new(b), None, None)
}

#[test]
fn dialog_ok_applies_theme() {
    locale::set_language(Language::En);
    let down = crate::KeyEvent::new(crate::Key::Down, crate::Mods::NONE);
    let mut app = dialog_app(&[down, crate::kb::ENTER]);
    let mut s = Settings::default();
    let themes = available_themes(&[]);
    assert!(settings_dialog_with(&mut app, &mut s, &themes));
    assert_eq!(s.theme, "builtin:classic");
    assert_eq!(app.palette, palettes::APP_COLOR.to_vec());
    locale::set_language(Language::En);
}

#[test]
fn dialog_cancel_restores() {
    locale::set_language(Language::En);
    let down = crate::KeyEvent::new(crate::Key::Down, crate::Mods::NONE);
    let mut app = dialog_app(&[down, down, crate::kb::ESC]);
    let mut s = Settings { pattern: '▓', ..Settings::default() };
    s.apply(&mut app).unwrap();
    let before = app.palette.clone();
    let s0 = s.clone();
    assert!(!settings_dialog_with(&mut app, &mut s, &available_themes(&[])));
    assert_eq!(s, s0);
    assert_eq!(app.palette, before);
    assert_eq!(app.desktop().pattern(), '▓');
    locale::set_language(Language::En);
}

#[test]
fn dialog_defaults_button() {
    locale::set_language(Language::En);
    let alt_d = crate::KeyEvent::new(crate::Key::Char('d'), crate::Mods::ALT);
    let mut app = dialog_app(&[alt_d, crate::kb::ENTER]);
    let mut s = Settings { pattern: '▓', reverse_buttons: true, language: LanguageChoice::En, ..Settings::default() };
    s.set("x", Json::from_i64(1));
    assert!(settings_dialog_with(&mut app, &mut s, &available_themes(&[])));
    assert_eq!(s.pattern, '░');
    assert!(!s.reverse_buttons);
    assert_eq!(s.get("x").and_then(Json::as_i64), Some(1), "свои настройки не сбрасываются");
    locale::set_language(Language::En);
}

#[test]
fn dialog_looks_right() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let f12 = crate::KeyEvent::new(crate::Key::F(12), crate::Mods::NONE);
    for lang in [Language::Ru, Language::En] {
        locale::set_language(lang);
        let mut app = dialog_app(&[f12, crate::kb::ESC]);
        // Снимок экрана, пока диалог открыт: F12 никто не обрабатывает,
        // и событие попадает в modal_hook.
        let shot = Rc::new(RefCell::new(String::new()));
        let sh = shot.clone();
        app.modal_hook = Some(Box::new(move |app, _| {
            app.redraw();
            *sh.borrow_mut() = app.screen_text();
        }));
        let mut s = Settings::default();
        settings_dialog_with(&mut app, &mut s, &available_themes(&[]));
        let text = shot.borrow().clone();
        if std::env::var("SHOW_DIALOG").is_ok() {
            println!("{}", text);
        }
        let want: &[&str] = if lang == Language::Ru {
            &[
                "Настройки",
                "Тема",
                "Стандартные цвета",
                "Gruvbox",
                "Цвета терминала",
                "Узор фона",
                "Язык",
                "Русский",
                "Окна при запуске",
                "Мозаикой",
                "Поменять кнопки мыши",
                "Двойной щелчок",
                "400",
                "По умолчанию",
            ]
        } else {
            &[
                "Settings",
                "Theme",
                "Terminal colors",
                "Desktop pattern",
                "Language",
                "Windows at start",
                "Swap mouse buttons",
                "Double click",
                "Defaults",
            ]
        };
        for w in want {
            assert!(text.contains(w), "нет «{}»:\n{}", w, text);
        }
    }
    locale::set_language(Language::En);
}
