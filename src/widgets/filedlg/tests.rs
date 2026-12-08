use super::*;

#[test]
fn wildcards() {
    assert!(wild_match("*.txt", "a.txt"));
    assert!(!wild_match("*.txt", "a.txt.bak"));
    assert!(wild_match("data?.csv", "data1.csv"));
    assert!(wild_match("*", "anything"));
    assert!(wild_match("*.*", "noext"));
    assert!(wild_match("a*b*c", "aXXbYYc"));
}

#[test]
fn sorting() {
    let f = |n: &str, d: bool| FileEntry { name: n.into(), is_dir: d, size: 0, modified: None };
    let mut v = [f("..", true), f("zdir", true), f("b.txt", false), f("a.txt", false)];
    v.sort_by(compare_entries);
    let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["a.txt", "b.txt", "zdir", ".."]);
}

#[test]
fn dates() {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1709296440);
    let (y, m, _, _, _) = civil_time(t);
    assert_eq!((y, m), (2024, 3));
}

// ---------- выбор диска ----------

use crate::event::{KeyEvent, Mods};
use crate::platform::HeadlessBackend;
use crate::Program;

fn app_with(keys: &[KeyEvent]) -> Program {
    let mut b = HeadlessBackend::new(80, 25);
    for k in keys {
        b.push_key(*k);
    }
    Program::new(Box::new(b), None, None)
}

fn alt(c: char) -> KeyEvent {
    KeyEvent::new(Key::Char(c), Mods::ALT)
}

#[test]
fn drive_labels_and_roots() {
    assert_eq!(drive_label(Path::new("C:\\")), "C:");
    assert_eq!(drive_label(Path::new("/media/usb")), "/media/usb");
    if cfg!(windows) {
        assert_eq!(root_of(Path::new("C:\\work\\a.txt")), PathBuf::from("C:\\"));
    } else {
        assert_eq!(root_of(Path::new("/home/a/b")), PathBuf::from("/"));
    }
    let d = DriveDialog::new(&[PathBuf::from("C:\\"), PathBuf::from("D:\\")], Path::new("D:\\"));
    assert_eq!(d.selection(), Some(PathBuf::from("D:\\")), "курсор — на текущем диске");
    let roots = [PathBuf::from("/"), PathBuf::from("/media/usb")];
    assert_eq!(current_drive(&roots, Path::new("/media/usb/фото")), Some(1));
    assert_eq!(current_drive(&roots, Path::new("/home/a")), Some(0));
}

#[test]
fn drive_button_only_where_needed() {
    let has =
        |d: &FileDialog| d.dlg.win.group.children.iter().any(|v| v.as_any().downcast_ref::<Button>().is_some_and(|b| b.command == cm::CHANGE_DRIVE));
    assert_eq!(has(&FileDialog::new("*", "Открыть", "~N~ame", fd::OPEN_BUTTON, 1)), cfg!(windows), "на Windows — всегда, иначе — по флагу");
    assert!(has(&FileDialog::new("*", "Открыть", "~N~ame", fd::OPEN_BUTTON | fd::DRIVE_BUTTON, 1)));
}

/// Кнопка «Диск…» → список дисков → Enter: диалог в корне диска.
#[test]
fn file_dialog_changes_drive() {
    let mut app = app_with(&[alt('d'), crate::event::kb::ENTER, crate::event::kb::ESC]);
    let d = FileDialog::new("*", "Открыть", "~N~ame", fd::OPEN_BUTTON | fd::DRIVE_BUTTON, 1);
    let roots = available_roots();
    let expect = roots[current_drive(&roots, &d.directory).unwrap()].clone();
    let (_cmd, d) = app.exec_dialog(d);
    assert_eq!(d.directory, expect);
}

#[test]
fn chdir_dialog_changes_drive() {
    let mut app = app_with(&[alt('d'), crate::event::kb::ENTER, crate::event::kb::ESC]);
    let roots = available_roots();
    let expect = roots[current_drive(&roots, &std::env::current_dir().unwrap()).unwrap()].clone();
    let (_cmd, d) = app.exec_dialog(ChDirDialog::new(cd::DRIVE_BUTTON, 1));
    assert_eq!(d.directory(), expect);
}

/// По-русски кнопка — «Дис~к~…» (Alt+К); список дисков поверх диалога.
#[test]
fn drive_button_in_russian() {
    use std::cell::RefCell;
    use std::rc::Rc;
    crate::locale::set_language(crate::locale::Language::Ru);
    let f12 = KeyEvent::new(Key::F(12), Mods::NONE);
    let mut app = app_with(&[f12, alt('к'), f12, crate::event::kb::ESC, crate::event::kb::ESC]);
    // Снимки экрана: F12 никто не обрабатывает — событие попадает в modal_hook.
    let shots = Rc::new(RefCell::new(Vec::<String>::new()));
    let sh = shots.clone();
    app.modal_hook = Some(Box::new(move |app, _| {
        app.redraw();
        sh.borrow_mut().push(app.screen_text());
    }));
    app.exec_dialog(FileDialog::new("*.txt", "Открыть файл", "~И~мя", fd::OPEN_BUTTON | fd::DRIVE_BUTTON, 1));
    crate::locale::set_language(crate::locale::Language::En);
    let shots = shots.borrow();
    if std::env::var("SHOW_DRIVE").is_ok() {
        println!("{}\n{}", shots[0], shots.get(1).cloned().unwrap_or_default());
    }
    assert!(shots[0].contains("Диск..."), "{}", shots[0]);
    assert!(shots.len() == 2 && shots[1].contains("═ Диск ═"), "Alt+К открывает список дисков");
}
