//! Тесты среды.

use super::*;
use tvision::event::MB_LEFT;
use tvision::platform::HeadlessBackend;

fn ide_with(keys: &[KeyEvent]) -> (Program, Ide) {
    let mut b = HeadlessBackend::new(120, 40);
    for k in keys {
        b.push_key(*k);
    }
    let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
    let mut ide = Ide::new(&mut app, FormDoc::new("Form1"), None);
    app.pump(&mut ide);
    (app, ide)
}

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tvcreator-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_file(&p);
    p
}

#[test]
fn property_edits_can_be_committed_as_one_undo_step() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.begin_property_transaction();
    ide.apply_prop(&mut app, "form.title", "Первое").unwrap();
    ide.apply_prop(&mut app, "form.title", "Второе").unwrap();
    ide.finish_property_transaction();
    assert_eq!(ide.doc.title, "Второе");
    ide.undo(&mut app);
    assert_eq!(ide.doc.title, "Форма");
    ide.redo(&mut app);
    assert_eq!(ide.doc.title, "Второе");
}

#[test]
fn duplicate_name_fix_preserves_links() {
    let (mut app, mut ide) = ide_with(&[]);
    let row = ide.doc.insert(&[], Node::layout(LayoutKind::HBox));
    ide.doc.insert(&row, Node::widget(Widget::new(WidgetKind::InputLine, "field")));
    let mut label = Widget::new(WidgetKind::Label, "field");
    label.link = "field".into();
    ide.doc.insert(&row, Node::widget(label));
    ide.changed(&mut app);
    let issue = ide.doc.issues().into_iter().find(|p| p.code == "duplicate-widget-name").unwrap();
    assert!(ide.fix_problem(&mut app, &issue));
    assert_eq!(ide.doc.widgets().iter().filter(|w| w.name == "field").count(), 1);
    let widgets = ide.doc.widgets();
    let label = widgets.iter().find(|w| w.kind == WidgetKind::Label).unwrap();
    assert_eq!(label.link, "field");
}

/// Индекс пункта палитры для виджета.
fn pal(k: WidgetKind) -> usize {
    6 + WidgetKind::ALL.iter().position(|x| *x == k).unwrap()
}

#[test]
fn screen_has_all_panes() {
    let (mut app, _ide) = ide_with(&[]);
    app.redraw();
    let s = app.screen_text();
    for w in ["Виджеты", "Объекты", "Форма", "Свойства", "TVCreator — без имени.tvui", "Строка (HBox)", "Form1 — Dialog", "Пустая форма"]
    {
        assert!(s.contains(w), "нет «{}»:\n{}", w, s);
    }
}

#[test]
fn small_screen_keeps_canvas_usable() {
    let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), Some(menu()), Some(status()));
    let ide = Ide::new(&mut app, FormDoc::new("Small"), None);
    let c = app.find::<Canvas>(ide.ids.2).unwrap();
    assert!(c.vs.size.x >= 30, "{}", c.vs.size.x);
    app.redraw();
}

#[test]
fn panels_survive_resize_and_restart() {
    let path = temp("panels.settings.json");
    let mut app = Program::new(Box::new(HeadlessBackend::new(120, 40)), Some(menu()), Some(status()));
    let mut ide = Ide::with_themes(&mut app, FormDoc::new("T"), None, load_themes(&[]), Some(path.clone()));
    app.find_mut::<MainWindow>(ide.window).unwrap().change_bounds(Rect::new(0, 0, 80, 23));
    ide.idle(&mut app);
    assert!(app.find::<Canvas>(ide.ids.2).unwrap().vs.size.x >= 30);
    app.find_mut::<MainWindow>(ide.window).unwrap().toggle_panel(true);
    ide.save_on_exit(&app);
    let expected = app.find::<MainWindow>(ide.window).unwrap().panel_settings();
    let mut other = Program::new(Box::new(HeadlessBackend::new(120, 40)), Some(menu()), Some(status()));
    let reopened = Ide::with_themes(&mut other, FormDoc::new("T"), None, load_themes(&[]), Some(path.clone()));
    let actual = other.find::<MainWindow>(reopened.window).unwrap().panel_settings();
    for key in ["left", "right", "show_left", "show_props"] {
        assert_eq!(actual.get(key), expected.get(key));
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn property_editor_shows_props() {
    use crate::props::props;
    let (mut app, ide) = ide_with(&[]);
    let list = props(&ide.doc, &ide.sel);
    assert!(!list.is_empty());
    let ed = app.find::<PropEditor>(ide.ids.3).expect("PropEditor");
    assert_eq!(ed.grid().properties().len(), list.len(), "сетка свойств не заполнена");
    app.redraw();
    let first = &list[0];
    let s = app.screen_text();
    assert!(s.contains(first.label) || s.contains(&first.value), "на экране нет первого свойства «{}»:\n{}", first.label, s);
}

#[test]
fn save_commits_inline_property_and_keeps_selected_row() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("inline.tvui");
    assert!(ide.save_to(&mut app, &path));
    app.focus(ide.ids.3);
    for key in [Key::Down, Key::Char('X')] {
        app.handle(Event::KeyDown(KeyEvent::new(key, Mods::NONE)), Some(&mut ide));
    }
    app.handle(Event::KeyDown(kb::F2), Some(&mut ide));
    assert_eq!(FormDoc::load(&path).unwrap().title, "ФормаX");
    assert_eq!(app.find::<PropEditor>(ide.ids.3).unwrap().grid().current_row(), 1);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn invalid_inline_property_prevents_save_without_losing_input() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("invalid-inline.tvui");
    assert!(ide.save_to(&mut app, &path));
    app.focus(ide.ids.3);
    app.handle(Event::KeyDown(KeyEvent::new(Key::Char('!'), Mods::NONE)), Some(&mut ide));
    assert!(!ide.save(&mut app));
    assert_eq!(ide.doc.name, "Form1");
    assert_eq!(app.find::<PropEditor>(ide.ids.3).unwrap().grid().value("Имя типа"), Some("Form1!"));
    app.handle(Event::KeyDown(KeyEvent::new(Key::Esc, Mods::NONE)), Some(&mut ide));
    app.pump(&mut ide);
    assert_eq!(app.find::<PropEditor>(ide.ids.3).unwrap().grid().value("Имя типа"), Some("Form1"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn refresh_keeps_unselected_branches_collapsed() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, 1);
    ide.add(&mut app, pal(WidgetKind::Button));
    ide.sel = Sel::Form;
    ide.refresh_selection(&mut app);
    app.find_mut::<TreeView>(ide.ids.1).unwrap().set_expanded(&[0, 0, 0], false);
    ide.apply_prop(&mut app, "form.title", "New title").unwrap();
    assert!(!app.find::<TreeView>(ide.ids.1).unwrap().roots()[0].children[0].children[0].expanded);
}

#[test]
fn generation_saves_snapshot_and_protects_foreign_source() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("safe-generate.tvui");
    assert!(ide.save_to(&mut app, &path));
    let out = codegen::output_path(&path, &ide.doc);
    std::fs::write(&out, "// user module").unwrap();
    assert!(ide.generate(&mut app).is_none());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "// user module");
    std::fs::remove_file(&out).unwrap();
    ide.apply_prop(&mut app, "form.title", "Saved snapshot").unwrap();
    assert!(ide.generate(&mut app).is_some());
    assert_eq!(FormDoc::load(&path).unwrap(), ide.doc);
    assert!(!ide.is_dirty());
    std::fs::remove_file(out).unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn f9_requires_confirmation_before_replacing_another_forms_code() {
    let root = temp("f9-output-owner");
    std::fs::create_dir_all(&root).unwrap();
    let first = root.join("first.tvui");
    let second = root.join("second.tvui");
    let (mut app, mut ide) = ide_with(&[]);
    assert!(ide.save_to(&mut app, &first));
    let output = ide.generate(&mut app).unwrap();
    let first_code = std::fs::read_to_string(&output).unwrap();
    assert!(ide.save_to(&mut app, &second));
    ide.apply_prop(&mut app, "form.title", "Other form").unwrap();
    assert!(ide.generate(&mut app).is_none());
    assert_eq!(std::fs::read_to_string(&output).unwrap(), first_code);
    app.put_event(Event::command_event(cm::YES));
    assert_eq!(ide.generate(&mut app), Some(output.clone()));
    assert!(std::fs::read_to_string(&output).unwrap().lines().next().unwrap().contains("second.tvui"));
    for path in [first, second, output] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn external_edit_is_not_overwritten_without_confirmation() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("external-edit.tvui");
    assert!(ide.save_to(&mut app, &path));
    let mut other = ide.doc.clone();
    other.title = "External".into();
    other.save(&path).unwrap();
    assert!(!ide.save(&mut app)); // Esc в диалоге конфликта.
    assert_eq!(FormDoc::load(&path).unwrap().title, "External");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn recovery_keeps_draft_separate_and_is_removed_after_save() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("recover.tvui");
    assert!(ide.save_to(&mut app, &path));
    let recovery = ide.recovery_path().unwrap();
    ide.apply_prop(&mut app, "form.title", "Draft").unwrap();
    assert!(recovery.exists());
    assert_ne!(FormDoc::load(&path).unwrap().title, "Draft");
    let j = tvision::json::parse_json(&std::fs::read_to_string(&recovery).unwrap()).unwrap();
    assert_eq!(FormDoc::from_json(j.get("form").unwrap()).unwrap().title, "Draft");
    assert!(ide.save(&mut app));
    assert!(!recovery.exists());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn draft_survives_cancelled_open_and_load_failure() {
    let (mut app, mut ide) = ide_with(&[]);
    let current = temp("open-draft-current.tvui");
    let target = temp("open-draft-target.tvui");
    assert!(ide.save_to(&mut app, &current));
    ide.apply_prop(&mut app, "form.title", "Draft").unwrap();
    let recovery = ide.recovery_path().unwrap();
    let draft = std::fs::read(&recovery).unwrap();

    app.put_event(Event::command_event(cm::NO));
    app.put_event(Event::KeyDown(kb::ESC));
    ide.handle_event(&mut app, &mut Event::command_event(CM_OPEN));
    assert_eq!(std::fs::read(&recovery).unwrap(), draft);

    std::fs::write(&target, "{").unwrap();
    ide.open_path(&mut app, &target);
    assert_eq!(std::fs::read(&recovery).unwrap(), draft);
    assert_eq!(ide.path.as_deref(), Some(current.as_path()));
    assert_eq!(ide.doc.title, "Draft");
    assert!(ide.is_dirty());

    FormDoc::new("Replacement").save(&target).unwrap();
    ide.open_path(&mut app, &target);
    assert!(!recovery.exists());
    assert!(!ide.is_dirty());
    assert_eq!(ide.doc.name, "Replacement");
    std::fs::remove_file(current).unwrap();
    std::fs::remove_file(target).unwrap();
}

#[test]
fn open_uses_the_loaded_text_to_detect_external_edits() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("open-snapshot.tvui");
    let original = FormDoc::new("Opened");
    let text = format!("\n{}\n", original.to_text());
    std::fs::write(&path, &text).unwrap();
    ide.open_path(&mut app, &path);
    assert_eq!(ide.doc, original);
    assert_eq!(ide.disk_text.as_deref(), Some(text.as_str()));
    assert!(ide.save(&mut app));

    let (doc, snapshot) = FormDoc::load_with_text(&path).unwrap();
    let external = FormDoc::new("External");
    external.save(&path).unwrap();
    assert!(!ide.save(&mut app));
    let mut startup = Ide::with_snapshot(&mut app, doc, Some(path.clone()), Some(snapshot), load_themes(&[]), None);
    assert_eq!(startup.doc, original);
    assert!(!startup.save(&mut app));
    assert_eq!(FormDoc::load(&path).unwrap(), external);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn restored_draft_still_detects_external_edit() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("recover-conflict.tvui");
    assert!(ide.save_to(&mut app, &path));
    ide.apply_prop(&mut app, "form.title", "Draft").unwrap();
    let mut external = ide.doc.clone();
    external.title = "External".into();
    external.save(&path).unwrap();
    drop(ide);
    let mut reopened = Ide::new(&mut app, external, Some(path.clone()));
    app.put_event(Event::command_event(cm::YES));
    reopened.offer_recovery(&mut app);
    assert_eq!(reopened.doc.title, "Draft");
    assert!(!reopened.save(&mut app));
    assert_eq!(FormDoc::load(&path).unwrap().title, "External");
    reopened.clear_recovery(&mut app);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn undo_to_last_save_clears_dirty_and_redo_recreates_draft() {
    let (mut app, mut ide) = ide_with(&[]);
    let path = temp("undo-clean.tvui");
    assert!(ide.save_to(&mut app, &path));
    ide.apply_prop(&mut app, "form.title", "Saved title").unwrap();
    assert!(ide.save(&mut app));
    ide.apply_prop(&mut app, "form.title", "Next edit").unwrap();
    let draft = ide.recovery_path().unwrap();
    assert!(draft.exists());
    ide.undo(&mut app);
    assert_eq!(ide.doc.title, "Saved title");
    assert!(!ide.is_dirty());
    assert!(!draft.exists());
    assert!(ide.confirm_discard(&mut app));
    ide.redo(&mut app);
    assert_eq!(ide.doc.title, "Next edit");
    assert!(ide.is_dirty());
    assert!(ide.recovery_path().unwrap().exists());
    ide.clear_recovery(&mut app);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn parallel_recovery_drafts_survive_other_session_and_can_be_reopened() {
    let root = temp("parallel-recovery");
    std::fs::create_dir_all(&root).unwrap();
    let settings = root.join("settings.json");
    let original = FormDoc::new("Parallel");
    let path = root.join("form.tvui");
    original.save(&path).unwrap();

    for form_path in [Some(path.clone()), None] {
        let (mut app_a, _) = ide_with(&[]);
        let (mut app_b, _) = ide_with(&[]);
        let (mut app_c, _) = ide_with(&[]);
        let new_ide = |app: &mut Program| Ide::with_themes(app, original.clone(), form_path.clone(), load_themes(&[]), Some(settings.clone()));
        let mut a = new_ide(&mut app_a);
        let mut b = new_ide(&mut app_b);
        a.apply_prop(&mut app_a, "form.title", "Draft A").unwrap();
        b.apply_prop(&mut app_b, "form.title", "Draft B").unwrap();
        let draft_a = a.recovery_path().unwrap();
        let draft_b = b.recovery_path().unwrap();
        assert_ne!(draft_a, draft_b);
        let bytes_b = std::fs::read(&draft_b).unwrap();
        assert_ne!(std::fs::read(&draft_a).unwrap(), bytes_b);

        let mut reopened = new_ide(&mut app_c);
        app_c.put_event(Event::command_event(cm::YES));
        reopened.offer_recovery(&mut app_c);
        assert_eq!(reopened.doc, original); // Живые сеансы держат блокировки.
        if form_path.is_some() {
            assert!(a.save(&mut app_a));
        } else {
            a.clear_recovery(&mut app_a);
        }
        assert!(!draft_a.exists());
        assert_eq!(std::fs::read(&draft_b).unwrap(), bytes_b);

        drop(b);
        reopened.offer_recovery(&mut app_c);
        assert_eq!(reopened.doc.title, "Draft B");
        assert!(!draft_b.exists());
        assert!(reopened.recovery_path().unwrap().exists());
        reopened.clear_recovery(&mut app_c);
    }
    std::fs::remove_file(path).unwrap();
    if settings.exists() {
        std::fs::remove_file(settings).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn enter_in_palette_adds() {
    // Фокус — на палитре (первый выбираемый); Enter — добавить «Строку».
    let (_app, ide) = ide_with(&[kb::ENTER]);
    assert_eq!(ide.doc.root.children.len(), 1);
    assert_eq!(ide.doc.root.children[0].layout_kind(), Some(LayoutKind::HBox));
    assert_eq!(ide.sel, Sel::Node(vec![0]));
    assert!(ide.is_dirty());
}

#[test]
fn filtered_palette_adds_real_kind_and_empty_filter_adds_nothing() {
    let (mut app, mut ide) = ide_with(&[]);
    let filter = app.find::<MainWindow>(ide.window).unwrap().filter;
    app.find_mut::<InputLine>(filter).unwrap().set_text("SpinBox");
    ide.idle(&mut app);
    app.handle(Event::command_event(CM_ADD), Some(&mut ide));
    assert_eq!(ide.doc.widgets()[0].kind, WidgetKind::SpinBox);
    app.find_mut::<InputLine>(filter).unwrap().set_text("no-such-widget");
    ide.idle(&mut app);
    app.handle(Event::command_event(CM_ADD), Some(&mut ide));
    assert_eq!(ide.doc.widgets().len(), 1);
}

#[test]
fn link_editor_offers_only_compatible_targets() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::InputLine));
    ide.add(&mut app, pal(WidgetKind::Button));
    ide.add(&mut app, pal(WidgetKind::Combo));
    let grid = app.find::<PropEditor>(ide.ids.3).unwrap().grid();
    let link = grid.properties().iter().find(|p| p.name == "Строка ввода (имя)").unwrap();
    let tvision::PropKind::Enum(options) = &link.kind else { panic!("нужен выбор цели") };
    assert!(options.contains(&"input1".to_string()));
    assert!(!options.contains(&"button1".to_string()));
}

#[test]
fn list_editor_preserves_semicolons_and_undo() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::ListBox));
    let before = ide.doc.clone();
    ide.apply_list_lines(&mut app, "A; B\nе\u{301}👩🏽‍💻\n").unwrap();
    assert_eq!(ide.doc.widgets()[0].items, ["A; B", "е\u{301}👩🏽‍💻", ""]);
    assert_eq!(FormDoc::parse(&ide.doc.to_text()).unwrap(), ide.doc);
    ide.undo(&mut app);
    assert_eq!(ide.doc, before);
}

#[test]
fn duplicate_and_paste_keep_links_and_undo_whole_operation() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, 1);
    ide.add(&mut app, pal(WidgetKind::Label));
    ide.add(&mut app, pal(WidgetKind::InputLine));
    ide.sel = Sel::Node(vec![0]);
    let before = ide.doc.clone();
    ide.duplicate_node(&mut app);
    assert_eq!(ide.doc.root.children.len(), 2);
    assert!(ide.doc.problems().is_empty());
    let copy = &ide.doc.root.children[1];
    assert_eq!(copy.children[0].as_widget().unwrap().link, copy.children[1].as_widget().unwrap().name);
    ide.undo(&mut app);
    assert_eq!(ide.doc, before);
    ide.redo(&mut app);
    ide.copy_node(&mut app);
    ide.doc = FormDoc::new("Other");
    ide.sel = Sel::Form;
    ide.paste_node(&mut app);
    assert_eq!(ide.doc.root.children.len(), 1);
    assert!(ide.doc.problems().is_empty());
}

#[test]
fn diagnostic_navigation_selects_exact_property() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::Combo));
    let issue = ide.doc.issues().remove(0);
    ide.sel = Sel::Form;
    ide.refresh_selection(&mut app);
    ide.goto_problem(&mut app, &issue);
    assert_eq!(ide.sel, Sel::Node(vec![0]));
    let editor = app.find::<PropEditor>(ide.ids.3).unwrap();
    assert_eq!(editor.grid().properties()[editor.grid().current_row()].name, "Строка ввода (имя)");
}

#[test]
fn idle_updates_canvas_scrollbars_after_document_change() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.apply_prop(&mut app, "form.auto_size", "нет").unwrap();
    ide.apply_prop(&mut app, "form.width", "200").unwrap();
    ide.apply_prop(&mut app, "form.height", "80").unwrap();
    ide.idle(&mut app);
    let c = app.find::<Canvas>(ide.ids.2).unwrap();
    let expected = (c.scroller.limit.x - c.vs.size.x).max(0);
    assert_eq!(app.find::<ScrollBar>(c.scroller.h_scroll.unwrap()).unwrap().max, expected);
}

#[test]
fn narrow_window_does_not_add_from_hidden_palette() {
    let mut backend = HeadlessBackend::new(60, 25);
    backend.push_key(kb::ENTER);
    let mut app = Program::new(Box::new(backend), Some(menu()), Some(status()));
    let mut ide = Ide::new(&mut app, FormDoc::new("T"), None);
    app.pump(&mut ide);
    assert!(ide.doc.root.children.is_empty());
}

#[test]
fn invalid_input_blocks_selection_without_changing_canvas_highlight() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::InputLine));
    app.focus(ide.ids.3);
    app.handle(Event::KeyDown(KeyEvent::new(Key::Char('!'), Mods::NONE)), Some(&mut ide));
    let c = app.find_mut::<Canvas>(ide.ids.2).unwrap();
    c.picked = Some(Sel::Form);
    c.selected = Sel::Form;
    ide.idle(&mut app);
    assert_eq!(ide.sel, Sel::Node(vec![0]));
    assert_eq!(app.find::<Canvas>(ide.ids.2).unwrap().selected, ide.sel);
    assert_eq!(app.find::<PropEditor>(ide.ids.3).unwrap().grid().value("Имя"), Some("input1!"));
}

#[test]
fn build_form_save_generate() {
    let (mut app, mut ide) = ide_with(&[]);
    // Форма «подпись — поле» и строка кнопок.
    ide.add(&mut app, 3); // Form
    ide.add(&mut app, pal(WidgetKind::Label)); // внутрь формы
    ide.add(&mut app, pal(WidgetKind::InputLine)); // после подписи — подпись свяжется
    assert_eq!(ide.doc.node(&[0, 0]).unwrap().as_widget().unwrap().link, "input1");
    ide.apply_prop(&mut app, "w.name", "user").unwrap();
    ide.sel = Sel::Node(vec![0, 0]);
    ide.apply_prop(&mut app, "w.text", "~И~мя:").unwrap();
    assert_eq!(ide.doc.node(&[0, 0]).unwrap().as_widget().unwrap().link, "user", "ссылка переименована");
    ide.sel = Sel::Node(vec![]);
    ide.add(&mut app, 0); // HBox в корень
    ide.add(&mut app, 4); // пружина внутрь
    ide.add(&mut app, pal(WidgetKind::Button)); // после пружины
    ide.apply_prop(&mut app, "w.default", "да").unwrap();
    assert!(ide.doc.problems().is_empty(), "{:?}", ide.doc.problems());
    // Свойства формы.
    ide.sel = Sel::Form;
    ide.apply_prop(&mut app, "form.name", "LoginDialog").unwrap();
    assert!(ide.apply_prop(&mut app, "form.name", "плохое имя").is_err());
    // Сохранить и прочитать.
    let path = temp("login.tvui");
    assert!(ide.save_to(&mut app, &path));
    assert!(!ide.is_dirty());
    assert_eq!(FormDoc::load(&path).unwrap(), ide.doc);
    // Код — рядом с формой (окно «Код записан» закроет Esc терминала).
    let out = ide.generate(&mut app).unwrap();
    assert_eq!(out, path.with_file_name("login_dialog.rs"));
    let code = std::fs::read_to_string(&out).unwrap();
    assert!(code.contains("pub struct LoginDialog") && code.contains("Label::new(Rect::default(), \"~И~мя:\", Some(user))"), "{}", code);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&out);
}

#[test]
fn undo_redo_and_delete() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::Button));
    ide.add(&mut app, pal(WidgetKind::Button));
    assert_eq!(ide.doc.widgets().len(), 2);
    ide.delete(&mut app);
    assert_eq!(ide.doc.widgets().len(), 1);
    ide.undo(&mut app);
    assert_eq!(ide.doc.widgets().len(), 2);
    ide.redo(&mut app);
    assert_eq!(ide.doc.widgets().len(), 1);
    // Вверх/вниз и обёртка.
    ide.add(&mut app, pal(WidgetKind::InputLine));
    ide.shift(&mut app, -1);
    assert_eq!(ide.sel, Sel::Node(vec![0]));
    assert_eq!(ide.doc.widgets()[0].kind, WidgetKind::InputLine);
    ide.wrap(&mut app, LayoutKind::HBox);
    assert_eq!(ide.doc.node(&[0]).unwrap().layout_kind(), Some(LayoutKind::HBox));
}

#[test]
fn selection_follows_canvas_and_tree() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::Button));
    ide.add(&mut app, pal(WidgetKind::InputLine));
    // Щелчок на холсте (как его запоминает Canvas).
    app.find_mut::<Canvas>(ide.ids.2).unwrap().picked = Some(Sel::Node(vec![0]));
    ide.idle(&mut app);
    assert_eq!(ide.sel, Sel::Node(vec![0]));
    let t = app.find::<TreeView>(ide.ids.1).unwrap();
    assert_eq!(t.cursor_path().map(|p| p.to_vec()), Some(vec![0, 0, 0]), "дерево — на том же узле");
    // Курсор в дереве.
    app.find_mut::<TreeView>(ide.ids.1).unwrap().select_path(&[0, 0, 1]);
    ide.idle(&mut app);
    assert_eq!(ide.sel, Sel::Node(vec![1]));
    app.redraw();
    assert!(app.screen_text().contains("input1"), "свойства выбранного:\n{}", app.screen_text());
    // Команды по состоянию.
    ide.sel = Sel::Form;
    ide.idle(&mut app);
    assert!(!app.command_enabled(CM_DELETE) && app.command_enabled(CM_UNDO));
}

#[test]
fn quit_asks_when_dirty() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, 0);
    // Alt+X: окно не даёт выйти и спрашивает; Esc терминала — «Отмена».
    app.put_event(Event::command_event(cm::QUIT));
    app.pump(&mut ide);
    assert!(app.is_running(), "изменения не потеряны");
    // Без изменений — выход сразу.
    ide.set_dirty(false);
    app.put_event(Event::command_event(cm::QUIT));
    app.pump(&mut ide);
    assert!(!app.is_running());
}

#[test]
fn preview_and_code_window() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, pal(WidgetKind::Button));
    app.put_event(Event::command_event(CM_PREVIEW)); // модальный — закроет Esc
    app.pump(&mut ide);
    app.put_event(Event::command_event(CM_CODE));
    app.pump(&mut ide);
    app.redraw();
    let s = app.screen_text();
    assert!(s.contains("Код: form1.rs") && s.contains("pub struct Form1"), "{}", s);
}

#[test]
fn f7_connects_rust_highlighting_and_preserves_editor_behavior() {
    let (mut app, _ide) = ide_with(&[kb::f(7)]);
    let window = app.desktop().group.children.iter().find(|v| v.as_window().is_some_and(|w| w.title == "Код: form1.rs")).expect("окно F7");
    let editor = window.as_group().unwrap().children.iter().find_map(|v| v.as_any().downcast_ref::<Editor>()).expect("Editor окна F7");
    let text = editor.text();
    let keyword_line = text.lines().position(|line| line.starts_with("pub struct ")).unwrap();
    assert!(editor.syntax_line(0).iter().any(|span| span.kind == SyntaxKind::Comment));
    assert!(editor.syntax_line(keyword_line).iter().any(|span| span.kind == SyntaxKind::Keyword));
    assert!((0..text.lines().count()).any(|line| editor.syntax_line(line).iter().any(|span| span.kind == SyntaxKind::String)));
    let id = editor.vs.id;
    let origin = app.desktop().group.vs.origin + window.vs().origin + editor.vs.origin;
    let width = editor.vs.size.x;
    for bar in [editor.h_scroll, editor.v_scroll] {
        assert!(app.find::<ScrollBar>(bar.expect("полоса прокрутки")).is_some());
    }
    // Подсветка использует фон Editor из каждой текущей темы.
    for theme in load_themes(&[]) {
        app.set_theme(&theme.theme);
        app.redraw();
        let y = (origin.y + keyword_line as i32) as usize;
        let token = app.screen().get(origin.x as usize, y).attr;
        let blank = app.screen().get((origin.x + width - 1) as usize, y).attr;
        assert_eq!(color::fore(token), color::fore(SyntaxColors::default().keyword));
        assert_eq!(color::bg_rgb(token, &color::VGA_RGB), color::bg_rgb(blank, &color::VGA_RGB));
    }
    let editor = app.find_mut::<Editor>(id).unwrap();
    editor.set_select(Pos::new(0, 0), Pos::new(0, 3));
    let mut ctx = Ctx::new();
    ctx.clipboard.set("replacement");
    for mut event in [
        Event::KeyDown(kb::key(Key::Char('x'))),
        Event::KeyDown(kb::key(Key::Backspace)),
        Event::KeyDown(kb::key(Key::Del)),
        Event::Paste("replacement".into()),
        Event::command_event(cm::PASTE),
        Event::command_event(cm::CUT),
        Event::command_event(cm::CLEAR),
    ] {
        editor.handle_event(&mut event, &mut ctx);
        assert_eq!(editor.text(), text);
    }
    editor.handle_event(&mut Event::command_event(cm::COPY), &mut ctx);
    assert_eq!(ctx.clipboard.get(), "//!");
    assert_eq!(editor.text(), text);
}

// ---------- темы ----------

fn canvas_theme(app: &Program, ide: &Ide) -> Option<String> {
    app.find::<Canvas>(ide.ids.2).and_then(|c| c.form_theme.as_ref().map(|(n, _)| n.clone()))
}

#[test]
fn menu_has_theme_items() {
    let (mut app, _ide) = ide_with(&[KeyEvent::new(Key::Char('т'), Mods::ALT)]);
    app.redraw();
    let s = app.screen_text();
    assert!(s.contains("Среда") && s.contains("Форма на холсте"), "{}", s);
}

#[test]
fn ide_theme_from_menu_and_default() {
    let (mut app, mut ide) = ide_with(&[]);
    let classic = ide.themes.iter().position(|e| e.theme.base == tvision::theme::Base::Classic).unwrap();
    app.put_event(Event::command_event(CM_IDE_THEME + classic as u16));
    app.pump(&mut ide);
    assert_eq!(app.palette, ide.themes[classic].theme.palette);
    assert_eq!(ide.settings.theme, "builtin:classic");
    app.put_event(Event::command_event(CM_THEME_DEFAULT));
    app.pump(&mut ide);
    assert_eq!(app.palette, standard_palette(), "стандартные цвета для этого терминала");
    assert!(ide.settings.theme.is_empty());
}

#[test]
fn form_theme_paints_only_canvas() {
    let (mut app, mut ide) = ide_with(&[]);
    let ide_pal = app.palette.clone();
    let classic = ide.themes.iter().position(|e| e.theme.base == tvision::theme::Base::Classic).unwrap();
    app.put_event(Event::command_event(CM_FORM_THEME + classic as u16));
    app.pump(&mut ide);
    assert_eq!(app.palette, ide_pal, "цвета среды не меняются");
    assert_eq!(canvas_theme(&app, &ide).as_deref(), Some("Классическая"));
    app.redraw();
    let s = app.screen_text();
    assert!(s.contains("Тема формы: Классическая"), "{}", s);
    // Рамка диалога формы — в цвете классического серого диалога.
    let t = &ide.themes[classic].theme;
    let frame = [t.get(32), t.get(33)];
    assert!(app.screen().cells.iter().any(|c| c.ch == '┌' && frame.contains(&c.attr)));
    // Предпросмотр в теме формы возвращает цвета среды.
    app.put_event(Event::command_event(CM_PREVIEW));
    app.pump(&mut ide);
    assert_eq!(app.palette, ide_pal);
    app.put_event(Event::command_event(CM_FORM_THEME_SAME));
    app.pump(&mut ide);
    assert_eq!(canvas_theme(&app, &ide), None);
}

#[test]
fn choose_form_theme_dialog() {
    let down = KeyEvent::new(Key::Down, Mods::NONE);
    let chosen = |last: KeyEvent| {
        let mut b = HeadlessBackend::new(120, 40);
        b.push_key(down);
        b.push_key(last);
        let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
        let mut ide = Ide::new(&mut app, FormDoc::new("Form1"), None);
        app.put_event(Event::command_event(CM_FORM_THEME_CHOOSE));
        app.pump(&mut ide);
        (canvas_theme(&app, &ide), ide.themes[0].theme.name.clone())
    };
    let (got, first) = chosen(kb::ENTER);
    assert_eq!(got, Some(first));
    // Отмена возвращает прежнюю тему формы.
    assert_eq!(chosen(kb::ESC).0, None);
}

#[test]
fn themes_remembered_between_runs() {
    let cfg = std::env::temp_dir().join(format!("tvcreator-theme-cfg-{}", std::process::id())).join("settings.json");
    let _ = std::fs::remove_file(&cfg);
    let run = |cmds: &[u16]| {
        let mut app = Program::new(Box::new(HeadlessBackend::new(120, 40)), Some(menu()), Some(status()));
        let mut ide = Ide::with_themes(&mut app, FormDoc::new("Form1"), None, load_themes(&[]), Some(cfg.clone()));
        for c in cmds {
            app.put_event(Event::command_event(*c));
        }
        app.pump(&mut ide);
        let ft = canvas_theme(&app, &ide);
        (app.palette.clone(), ft)
    };
    let themes = load_themes(&[]);
    let mono = themes.iter().position(|e| e.theme.base == tvision::theme::Base::Monochrome).unwrap();
    let classic = themes.iter().position(|e| e.theme.base == tvision::theme::Base::Classic).unwrap();
    run(&[CM_IDE_THEME + mono as u16, CM_FORM_THEME + classic as u16]);
    let (pal, ft) = run(&[]);
    assert_eq!(pal, themes[mono].theme.palette);
    assert_eq!(ft.as_deref(), Some("Классическая"));
    let _ = std::fs::remove_dir_all(cfg.parent().unwrap());
}

#[test]
fn settings_dialog_saves_file_and_window() {
    let cfg = std::env::temp_dir().join(format!("tvcreator-std-settings-{}", std::process::id())).join("tvcreator.settings.json");
    let _ = std::fs::remove_file(&cfg);
    // Диалог: узор фона (Alt+Ф) → ↓ «▒», Enter — OK.
    let mut b = HeadlessBackend::new(120, 40);
    for k in [KeyEvent::new(Key::Char('ф'), Mods::ALT), KeyEvent::new(Key::Down, Mods::NONE), kb::ENTER] {
        b.push_key(k);
    }
    let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
    let mut ide = Ide::with_themes(&mut app, FormDoc::new("Form1"), None, load_themes(&[]), Some(cfg.clone()));
    app.put_event(Event::command_event(CM_SETTINGS));
    app.pump(&mut ide);
    assert_eq!(app.desktop().pattern(), '▒');
    let saved = Settings::load(&cfg).unwrap();
    assert_eq!(saved.pattern, '▒');
    assert_eq!(saved.language, LanguageChoice::Ru, "по умолчанию — русский");
    // При выходе запоминается окно среды.
    ide.save_on_exit(&app);
    assert!(Settings::load(&cfg).unwrap().window("tvcreator").is_some());
    // Следующий запуск применяет настройки сам.
    let mut app2 = Program::new(Box::new(HeadlessBackend::new(120, 40)), Some(menu()), Some(status()));
    let _ide2 = Ide::with_themes(&mut app2, FormDoc::new("Form1"), None, load_themes(&[]), Some(cfg.clone()));
    assert_eq!(app2.desktop().pattern(), '▒');
    let _ = std::fs::remove_dir_all(cfg.parent().unwrap());
}

/// В палитре виджетов подсвечен ровно один пункт — текущий (раньше
/// весь список был цвета ошибки: список диалога в обычном окне).
#[test]
fn widget_palette_highlights_one_item() {
    for keys in [vec![], vec![KeyEvent::new(Key::Down, Mods::NONE), KeyEvent::new(Key::Down, Mods::NONE)]] {
        let (mut app, ide) = ide_with(&keys);
        app.redraw();
        let pal = app.find::<ListBox>(ide.ids.0).unwrap();
        let (b, focused) = (pal.vs.bounds(), pal.focused);
        let win = app.desktop().group.children.iter().find_map(|v| v.as_window().filter(|w| w.title.starts_with("TVCreator"))).unwrap();
        // Экранные координаты: стол начинается под строкой меню.
        let o = win.group.vs.origin + app.desktop().group.vs.origin;
        let sc = app.screen();
        let rows: Vec<Attr> = (0..b.height()).map(|k| sc.cells[(o.y + b.a.y + k) as usize * sc.width + (o.x + b.a.x + 1) as usize].attr).collect();
        assert!(rows.iter().all(|&a| a != tvision::color::ERROR_ATTR), "{:x?}", rows);
        let hi: Vec<usize> = (0..rows.len()).filter(|&k| rows[k] != rows[if focused == 0 { 1 } else { 0 }]).collect();
        assert_eq!(hi, vec![focused], "подсвечен только текущий пункт: {:x?}", rows);
    }
}

/// Линии формы на холсте соединяются с рамкой и между собой, а в
/// палитре есть «Линия».
#[test]
fn lines_on_canvas() {
    assert!(palette_items().iter().any(|t| t.contains("Линия (Line)")));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("forms/props.tvui");
    let doc = FormDoc::load(&path).unwrap();
    // С учётом боковых панелей и разделителей форма должна помещаться целиком.
    let mut app = Program::new(Box::new(HeadlessBackend::new(140, 40)), Some(menu()), Some(status()));
    let ide = Ide::new(&mut app, doc, Some(path));
    let canvas = app.find::<Canvas>(ide.ids.2).unwrap();
    let form_width = canvas.built.as_ref().unwrap().group().vs.size.x;
    assert!(canvas.vs.size.x >= crate::canvas::FORM_OFFSET.x + form_width);
    app.redraw();
    let s = app.screen_text();
    // Форма на холсте неактивна — рамка одинарная: ├───┬───┤.
    assert!(s.contains("├────") && s.contains("─┬─") && s.contains("─┴─") && s.contains("────┤"), "{}", s);
}

#[test]
fn combo_after_input_links_itself() {
    let (mut app, mut ide) = ide_with(&[]);
    ide.add(&mut app, 0); // HBox
    ide.add(&mut app, pal(WidgetKind::InputLine));
    ide.add(&mut app, pal(WidgetKind::Combo)); // после строки — свяжется
    assert_eq!(ide.doc.node(&[0, 1]).unwrap().as_widget().unwrap().link, "input1");
    ide.add(&mut app, pal(WidgetKind::History)); // после списка — нет
    assert_eq!(ide.doc.node(&[0, 2]).unwrap().as_widget().unwrap().link, "");
    // Подпись не подписывает список: его подписывают через строку ввода.
    ide.add(&mut app, pal(WidgetKind::Label));
    ide.add(&mut app, pal(WidgetKind::Combo));
    let Sel::Node(combo) = ide.sel.clone() else { panic!("выбран список") };
    assert_eq!(combo, [0, 4]);
    assert_eq!(ide.doc.node(&[0, 3]).unwrap().as_widget().unwrap().link, "");
    assert_eq!(ide.doc.node(&combo).unwrap().as_widget().unwrap().link, "");
    // Переименование строки меняет и ссылку списка.
    ide.sel = Sel::Node(vec![0, 0]);
    ide.apply_prop(&mut app, "w.name", "city").unwrap();
    assert_eq!(ide.doc.node(&[0, 1]).unwrap().as_widget().unwrap().link, "city");
}

#[test]
fn icons_in_palette_and_tree() {
    let items = palette_items();
    assert_eq!(items[3], "🧩 Форма (Form)");
    for (i, k) in WidgetKind::ALL.iter().enumerate() {
        let prefix = items[6 + i].strip_suffix(k.title()).unwrap();
        assert!(prefix.starts_with(k.palette_icon()));
        assert_eq!(tvision::text::str_width(prefix), 3);
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("forms/login.tvui");
    let doc = FormDoc::load(&path).unwrap();
    let mut app = Program::new(Box::new(HeadlessBackend::new(140, 40)), Some(menu()), Some(status()));
    let _ide = Ide::new(&mut app, doc, Some(path));
    app.redraw();
    let s = app.screen_text();
    // Значки видны в палитре и в дереве объектов перед именами узлов.
    for w in ["═  Строка (HBox)", "🏷️ Подпись (Label)", "⌨️ Строка ввода (InputLine)", "Ξ Form", "▬ user — Строка ввода", "· промежуток 1"]
    {
        assert!(s.contains(w), "нет «{}»:\n{}", w, s);
    }
}

/// Высоты палитры и дерева объектов и положение разделителя между ними.
fn split_state(app: &Program, ide: &Ide) -> (i32, i32, i32) {
    let w = app.find::<MainWindow>(ide.window).unwrap();
    let h = |id| w.win.group.child(id).unwrap().vs().size.y;
    let pos = w.win.group.find::<Splitter>(w.splitter).unwrap().position();
    (h(w.palette), h(w.tree), pos)
}

#[test]
fn splitter_between_palette_and_tree() {
    let (mut app, ide) = ide_with(&[]);
    let (pal, tree, pos) = split_state(&app, &ide);
    assert!(pal > 0 && tree > 0, "{pal} {tree}");
    // Экранная строка разделителя: строка меню + верх окна + положение в окне.
    let origin = app.find::<MainWindow>(ide.window).unwrap().win.group.vs.origin;
    let row = 1 + origin.y + pos;
    let x = 1 + origin.x + 5;
    app.redraw();
    assert_eq!(app.screen().line_text(row as usize).chars().nth(x as usize), Some('─'), "{}", app.screen_text());
    let mouse = |app: &mut Program, ev: fn(MouseEvent) -> Event, y: i32, double: bool| {
        let m = MouseEvent { pos: Point::new(x, y), buttons: MB_LEFT, double, ..Default::default() };
        app.handle(ev(m), None);
    };

    // Мышью — на 4 строки вниз: палитра выше, дерево ниже на 4.
    mouse(&mut app, Event::MouseDown, row, false);
    mouse(&mut app, Event::MouseMove, row + 4, false);
    mouse(&mut app, Event::MouseUp, row + 4, false);
    assert_eq!(split_state(&app, &ide), (pal + 4, tree - 4, pos + 4));

    // Alt+↑ — на строку вверх (фокус в палитре).
    app.handle(Event::KeyDown(SPLIT_UP), None);
    assert_eq!(split_state(&app, &ide), (pal + 3, tree - 3, pos + 3));

    // Не меньше SPLIT_MIN строк у дерева.
    mouse(&mut app, Event::MouseDown, row + 3, false);
    mouse(&mut app, Event::MouseMove, row + 100, false);
    mouse(&mut app, Event::MouseUp, row + 100, false);
    let (p2, t2, _) = split_state(&app, &ide);
    assert_eq!((p2 + t2, t2), (pal + tree, SPLIT_MIN));

    // Изменение размера окна сохраняет долю, а не возвращает 1 : 2.
    app.handle(Event::KeyDown(SPLIT_UP), None);
    app.handle(Event::KeyDown(SPLIT_UP), None);
    let (p3, t3, _) = split_state(&app, &ide);
    let r = app.find::<MainWindow>(ide.window).unwrap().win.group.vs.bounds();

    let shorter = Rect::new(r.a.x, r.a.y, r.b.x, r.b.y - 10);
    app.find_mut::<MainWindow>(ide.window).unwrap().change_bounds(shorter);
    app.handle(Event::KeyDown(kb::f(12)), None);
    let (p4, t4, _) = split_state(&app, &ide);
    assert!(p4 > t4, "палитра осталась больше дерева: {p4} : {t4} (было {p3} : {t3})");
    app.find_mut::<MainWindow>(ide.window).unwrap().change_bounds(r);
    app.handle(Event::KeyDown(kb::f(12)), None);
    assert_eq!(split_state(&app, &ide).0 + split_state(&app, &ide).1, p3 + t3, "высоты вернулись");
    let (p5, t5, _) = split_state(&app, &ide);
    assert!((p5 - p3).abs() <= 1 && (t5 - t3).abs() <= 1, "доли сохранились: {p5}:{t5} против {p3}:{t3}");

    // Двойной щелчок — на исходное место.
    let (_, _, cur) = split_state(&app, &ide);
    mouse(&mut app, Event::MouseDown, 1 + origin.y + cur, true);
    assert_eq!(split_state(&app, &ide).2, pos);
}
