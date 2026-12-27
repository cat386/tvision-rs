use super::*;

#[test]
fn diagnostics_identify_node_and_property_without_changing_messages() {
    let mut doc = FormDoc::new("T");
    doc.insert(&[], Node::widget(Widget::new(WidgetKind::Combo, "combo")));
    let issues = doc.issues();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].path, Some(vec![0]));
    assert_eq!(issues[0].key, "w.link");
    assert_eq!(doc.problems(), issues.iter().map(|p| p.message.clone()).collect::<Vec<_>>());
}

#[test]
fn pasted_subtree_renames_internal_links_and_moves_without_cycles() {
    let mut doc = FormDoc::new("T");
    let group = doc.insert(&[], Node::layout(LayoutKind::VBox));
    let input = doc.insert(&group, Node::widget(Widget::new(WidgetKind::InputLine, "user")));
    let mut label = Widget::new(WidgetKind::Label, "label");
    label.link = "user".into();
    doc.insert(&input, Node::widget(label));
    let snapshot = doc.node(&group).unwrap().clone();
    let pasted = doc.paste_subtree(&group, &snapshot).unwrap();
    let copy = doc.node(&pasted).unwrap();
    assert_eq!(copy.children[1].as_widget().unwrap().link, copy.children[0].as_widget().unwrap().name);
    assert_ne!(copy.children[0].as_widget().unwrap().name, "user");
    assert!(doc.problems().is_empty());
    let before = doc.clone();
    assert!(doc.move_subtree(&group, &[0, 0]).is_err());
    assert_eq!(doc, before);
    let moved = doc.move_subtree(&[0, 0], &[]).unwrap();
    assert_eq!(doc.node(&moved).unwrap().as_widget().unwrap().name, "user");
}

#[test]
fn move_adjusts_destination_after_removing_earlier_sibling() {
    let mut doc = FormDoc::new("T");
    doc.insert(&[], Node::widget(Widget::new(WidgetKind::Button, "a")));
    doc.insert(&[], Node::layout(LayoutKind::VBox));
    assert_eq!(doc.move_subtree(&[0], &[1]).unwrap(), vec![0, 0]);
    assert_eq!(doc.node(&[0, 0]).unwrap().as_widget().unwrap().name, "a");
    let child = doc.insert(&[0], Node::layout(LayoutKind::HBox));
    let before = doc.clone();
    assert!(doc.move_subtree(&[0], &child).is_err());
    assert_eq!(doc, before);
}

#[test]
fn widget_metadata_remains_compatible() {
    let rows: Vec<_> = include_str!("../../tests/data/widget-kinds.tsv").lines().collect();
    assert_eq!(WidgetKind::ALL.len(), rows.len());
    for (index, (kind, row)) in WidgetKind::ALL.into_iter().zip(rows).enumerate() {
        let expected: Vec<_> = row.split('\t').collect();
        assert_eq!(format!("{kind:?}"), expected[0]);
        assert_eq!(kind as usize, index);
        assert_eq!([kind.key().to_string(), kind.icon().to_string(), kind.title().to_string(), kind.prefix().to_string()], expected[1..]);
        assert_eq!(WidgetKind::from_key(kind.key()), Some(kind));
        assert_eq!(WidgetKind::from_key(&kind.key().to_uppercase()), None);
    }
}

#[test]
fn duration_import_validation_and_build_keep_distinct_policies() {
    assert!(FormDoc::parse(
        r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"duration","name":"duration","text":"00:00:30","min":-10,"max":20}]}}"#
    )
    .is_err());
    let text = r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"duration","name":"duration","text":"00:00:30","min":0,"max":20}]}}"#;
    let doc = FormDoc::parse(text).unwrap();
    let widget = doc.widgets()[0];
    assert_eq!((widget.min, widget.max), (0, 20));
    assert_eq!(widget.text, "00:00:30");
    assert_eq!(doc.problems().len(), 1);
    let built = crate::build::make_widget(&doc, widget, None);
    assert_eq!(built.get_data(), tvision::Value::Str("00:00:20".into()));
    let mut invalid = widget.clone();
    invalid.text = "ошибка".into();
    invalid.min = 10;
    let built = crate::build::make_widget(&doc, &invalid, None);
    assert_eq!(built.get_data(), tvision::Value::Str("00:00:10".into()));
    invalid.kind = WidgetKind::TimePicker;
    let built = crate::build::make_widget(&doc, &invalid, None);
    assert_eq!(built.get_data(), tvision::Value::Str("00:00:00".into()));
}

#[test]
fn icons_are_distinct_and_narrow() {
    let mut all: Vec<char> = WidgetKind::ALL.iter().map(|k| k.icon()).collect();
    all.extend(LayoutKind::ALL.iter().map(|k| k.icon()));
    all.extend([STRETCH_ICON, SPACE_ICON]);
    for &c in &all {
        assert_eq!(tvision::text::char_width(c), 1, "значок {c:?} шире клетки");
        assert!(!c.is_whitespace(), "пустой значок");
    }
    let n = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), n, "значки повторяются");
}

fn sample() -> FormDoc {
    let mut d = FormDoc::new("LoginDialog");
    let form = d.insert(&[], Node::layout(LayoutKind::Form));
    let mut lbl = Widget::new(WidgetKind::Label, "label1");
    lbl.link = "user".into();
    d.insert(&form, Node::widget(lbl));
    d.insert(&form, Node::widget(Widget::new(WidgetKind::InputLine, "user")));
    d.insert(&[], Node::stretch(1));
    let row = d.insert(&[], Node::layout(LayoutKind::HBox));
    d.insert(&row, Node::stretch(1));
    let mut ok = Widget::new(WidgetKind::Button, "ok");
    ok.command = "CM_LOGIN".into();
    ok.default = true;
    d.insert(&row, Node::widget(ok));
    d
}

#[test]
fn log_limits_from_file() {
    for (limit, expected) in [(1, 1), (4096, 4096), (1_000_000_000, 1_000_000_000)] {
        let text = format!(
            r#"{{"tvcreator": 1, "layout": {{"type": "vbox", "items": [
                {{"type": "log", "name": "events", "max": {limit}, "max_bytes": {limit}}}
            ]}}}}"#
        );
        let doc = FormDoc::parse(&text).unwrap();
        let w = doc.widgets()[0];
        assert_eq!((w.max, w.max_bytes), (expected, expected), "предел из файла: {limit}");
        assert_eq!(FormDoc::parse(&doc.to_text()).unwrap(), doc);
    }
}

#[test]
fn roundtrip_file() {
    let d = sample();
    let text = d.to_text();
    assert!(text.contains("\"type\": \"form\"") && text.contains("\"link\": \"user\""), "{}", text);
    assert_eq!(FormDoc::parse(&text).unwrap(), d);
    assert!(FormDoc::parse("{\"name\": 1}").is_err());
    assert!(FormDoc::parse("{\"tvcreator\": 1, \"layout\": {\"type\": \"button\", \"name\": \"b\"}}").is_err());
}

#[test]
fn strict_format_version_and_size() {
    assert!(FormDoc::parse(r#"{"tvcreator":2,"layout":{"type":"vbox","items":[]}}"#).unwrap_err().contains("Неподдерживаемая версия"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"size":[10,12],"layout":{"type":"vbox","items":[]}}"#).unwrap_err().contains("Ширина формы"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"size":[40],"layout":{"type":"vbox","items":[]}}"#).unwrap_err().contains("ровно"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"size":"wide","layout":{"type":"vbox","items":[]}}"#).unwrap_err().contains("массивом"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"kind":"pane","layout":{"type":"vbox","items":[]}}"#).unwrap_err().contains("вид формы"));
}

#[test]
fn strict_layout_margins() {
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","margins":[1],"items":[]}}"#).unwrap_err().contains("ровно четыре"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","margins":[1,2,3,4],"items":[]}}"#).is_ok());
}

#[test]
fn custom_commands_must_fit_command_range() {
    let mut d = FormDoc::new("T");
    d.command_base = 250;
    let col = d.insert(&[], Node::layout(LayoutKind::VBox));
    for i in 0..7 {
        let mut b = Widget::new(WidgetKind::Button, &format!("button{i}"));
        b.command = format!("CM_{i}");
        d.insert(&col, Node::widget(b));
    }
    assert!(d.issues().iter().any(|p| p.code == "custom-command-range"));
}

#[test]
fn strict_widget_json_types() {
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"input","name":7}]}}"#).unwrap_err().contains("name"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"button","name":"b","default":"yes"}]}}"#)
        .unwrap_err()
        .contains("default"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"listbox","name":"l","items":[1]}]}}"#)
        .unwrap_err()
        .contains("items"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"spinbox","name":"n","min":10,"max":2}]}}"#)
        .unwrap_err()
        .contains("Минимум"));
}

#[test]
fn strict_widget_numeric_ranges() {
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"history","name":"h","history_id":65536}]}}"#)
        .unwrap_err()
        .contains("65535"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"log","name":"l","max_bytes":0}]}}"#)
        .unwrap_err()
        .contains("байтов"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"input","name":"i","max_len":0}]}}"#)
        .unwrap_err()
        .contains("max_len"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"rating","name":"r","max":11}]}}"#)
        .unwrap_err()
        .contains("оценки"));
    assert!(FormDoc::parse(r#"{"tvcreator":1,"layout":{"type":"vbox","items":[{"type":"log","name":"l","max":0}]}}"#)
        .unwrap_err()
        .contains("записей"));
}

/// Каждый вид виджета сохраняется и читается без потерь — и с
/// заданными свойствами, и со значениями по умолчанию.
#[test]
fn every_kind_roundtrips() {
    let mut d = FormDoc::new("All");
    let col = d.insert(&[], Node::layout(LayoutKind::VBox));
    for (i, k) in WidgetKind::ALL.into_iter().enumerate() {
        let mut w = Widget::new(k, &format!("w{}", i));
        match k {
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::InputLong => {
                w.min = -5;
                w.max = 50;
            }
            WidgetKind::History => w.history_id = 7,
            WidgetKind::MultiCheckBoxes => w.states = "-+?x".into(),
            WidgetKind::LogView => {
                w.max = 50;
                w.max_bytes = 4096;
            }
            _ => {}
        }
        d.insert(&col, Node::widget(w));
    }
    let back = FormDoc::parse(&d.to_text()).unwrap();
    assert_eq!(back, d);
    // Файл без необязательных ключей даёт значения по умолчанию.
    for k in WidgetKind::ALL {
        let j = format!("{{\"tvcreator\": 1, \"layout\": {{\"type\": \"vbox\", \"items\": [{{\"type\": \"{}\", \"name\": \"x\"}}]}}}}", k.key());
        let doc = FormDoc::parse(&j).unwrap();
        assert_eq!(doc.widgets()[0], &Widget::new(k, "x"), "{:?}", k);
    }
}

#[test]
fn links_and_states() {
    use WidgetKind::*;
    assert!(Label.can_link_to(InputLine) && Label.can_link_to(Slider) && !Label.can_link_to(Combo));
    assert!(Combo.can_link_to(InputLong) && !Combo.can_link_to(Memo) && !History.can_link_to(Label));
    assert!(!Button.can_link_to(InputLine));
    assert!(check_states(2, " X").is_ok());
    assert!(check_states(16, " +-").is_ok(), "16 пунктов × 2 бита");
    assert!(check_states(17, " +-").is_err());
    assert!(check_states(1, "x").is_err());
    assert_eq!(state_bits(5), (4, "FOUR_BITS"));
    let mut d = FormDoc::new("T");
    let row = d.insert(&[], Node::layout(LayoutKind::HBox));
    d.insert(&row, Node::widget(Widget::new(Combo, "c")));
    assert!(d.problems().iter().any(|p| p.contains("не связан")), "{:?}", d.problems());
    d.insert(&[0, 0], Node::widget(Widget::new(InputLine, "i")));
    d.node_mut(&[0, 0]).unwrap().as_widget_mut().unwrap().link = "i".into();
    assert!(d.problems().is_empty(), "{:?}", d.problems());
}

#[test]
fn insert_remove_shift_wrap() {
    let mut d = sample();
    // Выбран виджет — новый встаёт после него.
    let user = d.find_widget("user").unwrap();
    assert_eq!(user, vec![0, 1]);
    let p = d.insert(&user, Node::widget(Widget::new(WidgetKind::Button, "b2")));
    assert_eq!(p, vec![0, 2]);
    // Вверх и вниз.
    assert_eq!(d.shift(&p, -1), Some(vec![0, 1]));
    assert_eq!(d.shift(&[0, 0], -1), None);
    // Обернуть в строку: уточнения переходят к обёртке.
    d.node_mut(&[0, 1]).unwrap().item.stretch = 2;
    let w = d.wrap(&[0, 1], LayoutKind::HBox);
    assert_eq!(d.node(&w).unwrap().layout_kind(), Some(LayoutKind::HBox));
    assert_eq!(d.node(&w).unwrap().item.stretch, 2);
    assert_eq!(d.node(&[0, 1, 0]).unwrap().as_widget().unwrap().name, "b2");
    // Удалить: выбирается сосед.
    assert_eq!(d.remove(&[0, 1]), Some(vec![0, 1]));
    assert_eq!(d.remove(&[]), None);
}

#[test]
fn names_and_commands() {
    let mut d = sample();
    assert_eq!(d.unique_name("button"), "button1");
    assert_eq!(command_value(&d, "OK"), Some(tvision::cm::OK));
    assert_eq!(custom_commands(&d), vec![("CM_LOGIN".to_string(), 100)]);
    d.rename("user", "login");
    assert_eq!(d.widgets()[0].link, "login");
    assert!(d.problems().is_empty(), "{:?}", d.problems());
    d.node_mut(&[0, 1]).unwrap().as_widget_mut().unwrap().name = "ok".into();
    d.node_mut(&[2, 1]).unwrap().as_widget_mut().unwrap().command = "save".into();
    let p = d.problems();
    assert!(
        p.iter().any(|x| x.contains("дважды")) && p.iter().any(|x| x.contains("команда")) && p.iter().any(|x| x.contains("несуществующий")),
        "{:?}",
        p
    );
    assert!(is_ident("user_name2") && !is_ident("Name") && !is_ident("fn") && !is_ident("2a"));
    assert!(is_type_name("LoginDialog") && !is_type_name("login"));
}
