use std::time::Duration;
use tvision::*;

fn key(view: &mut dyn View, key: Key) {
    view.vs_mut().state |= sf::FOCUSED | sf::SELECTED;
    view.handle_event(&mut Event::KeyDown(KeyEvent::new(key, Mods::NONE)), &mut Ctx::new());
}

#[test]
fn valid_times_and_duration_overflow() {
    assert_eq!(TimeOfDay::new(23, 59, 59).unwrap().to_string(), "23:59:59");
    assert!(TimeOfDay::new(24, 0, 0).is_none());
    assert!("12:60:00".parse::<TimeOfDay>().is_err());
    assert!("12:00:60".parse::<TimeOfDay>().is_err());
    assert_eq!(parse_duration("25:02:03").unwrap().as_secs(), 90123);
    assert_eq!(parse_duration(&format_duration(Duration::from_secs(u64::MAX))).unwrap().as_secs(), u64::MAX);
    assert!(parse_duration("999999999999999999:00:00").is_none());
    assert!(parse_duration("-01:00:00").is_none());
}

#[test]
fn time_wrap_and_duration_range() {
    let mut time = TimePicker::new(Rect::new(0, 0, 14, 1), TimeOfDay::new(23, 59, 59).unwrap());
    time.il.set_cursor_pos(7);
    key(&mut time, Key::Up);
    assert_eq!(time.time().unwrap().to_string(), "00:00:00");
    key(&mut time, Key::Down);
    assert_eq!(time.time().unwrap().to_string(), "23:59:59");
    let mut duration =
        DurationEdit::new(Rect::new(0, 0, 24, 1), Duration::from_secs(60)).with_range(Duration::from_secs(30), Duration::from_secs(90));
    duration.il.set_cursor_pos(0);
    key(&mut duration, Key::Up);
    assert_eq!(duration.duration().unwrap().as_secs(), 90);
    key(&mut duration, Key::Down);
    assert_eq!(duration.duration().unwrap().as_secs(), 30);
    assert_eq!(duration.get_data(), Value::Str("00:00:30".into()));
    duration.set_data(&Value::Str("00:01:00".into()));
    assert_eq!(duration.duration().unwrap().as_secs(), 60);
}

#[test]
fn mouse_buttons_and_invalid_input_validation() {
    let mut time = TimePicker::new(Rect::new(0, 0, 12, 1), TimeOfDay::new(12, 0, 0).unwrap());
    time.il.set_cursor_pos(0);
    let mut ctx = Ctx::new();
    time.handle_event(&mut Event::MouseDown(MouseEvent { pos: Point::new(10, 0), buttons: 1, ..Default::default() }), &mut ctx);
    assert_eq!(time.time().unwrap().hour(), 13);
    time.il.set_text("25:00:00");
    assert_eq!(time.get_data(), Value::None);
    assert!(!time.valid(cm::OK, &mut ctx));
    assert!(time.valid(cm::CANCEL, &mut ctx));
    let duration = DurationEdit::new(Rect::default(), Duration::from_secs(100)).with_range(Duration::from_secs(30), Duration::from_secs(90));
    assert_eq!(duration.duration().unwrap().as_secs(), 90);
}
