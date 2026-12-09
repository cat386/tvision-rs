//! Форма настроек: Combo, InputLong, MultiCheckBoxes и Memo.
//! `cargo run --example input_controls`. F2 — открыть; Esc — отменить.
//! В списке: ↓ — открыть, Enter — выбрать. В правах: пробел меняет состояние.

use tvision::*;

const CM_SETTINGS: u16 = 100;

#[derive(Clone, Debug, PartialEq)]
struct Settings {
    environment: String,
    limit: i64,
    rights: u32,
    notes: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            environment: "development".into(), limit: 32, rights: 1 | (2 << 2), notes: "Проверить настройки перед запуском.\n".into()
        }
    }
}

impl Settings {
    fn data(&self) -> Value {
        Value::List(vec![Value::Str(self.environment.clone()), Value::Int(self.limit), Value::U32(self.rights), Value::Str(self.notes.clone())])
    }

    fn apply(&mut self, command: u16, dialog: &Dialog) {
        // Отмена не меняет модель, даже если пользователь уже отредактировал поля.
        if command == cm::OK {
            let data = dialog.get_data();
            let values = data.as_list().expect("четыре поля формы");
            self.environment = values[0].as_str().unwrap_or_default().into();
            self.limit = values[1].as_int().unwrap_or_default();
            self.rights = values[2].as_u32().unwrap_or_default();
            self.notes = values[3].as_str().unwrap_or_default().into();
        }
    }

    fn describe(&self) -> String {
        let states = ["наследовать", "разрешить", "запретить"];
        let rights: Vec<_> = ["Чтение", "Запись", "Удаление"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                // TWO_BITS: каждому праву соответствуют два бита Value::U32.
                let state = (self.rights >> (i * 2)) & 3;
                format!("{name}: {}", states.get(state as usize).unwrap_or(&"неизвестно"))
            })
            .collect();
        format!("Среда: {}\nЛимит: {} (${:X})\n{}\nКомментарий:\n{}", self.environment, self.limit, self.limit, rights.join("\n"), self.notes)
    }
}

fn settings_dialog(model: &Settings) -> Dialog {
    let mut d = Dialog::centered(66, 21, "Дополнительные поля ввода");
    let environment = d.add(InputLine::new(Rect::new(18, 2, 48, 3), 30));
    d.add(Label::new(Rect::new(2, 2, 17, 3), "~С~реда:", Some(environment)));
    d.add(Combo::new(Rect::new(48, 2, 51, 3), environment, cbx::ONLY_LIST | cbx::NO_TRANSFER, &["development", "staging", "production"]));
    let limit = d.add(InputLong::new(Rect::new(18, 4, 30, 5), 8, 1, 255, il::HEX, "Лимит"));
    d.add(Label::new(Rect::new(2, 4, 17, 5), "~Л~имит:", Some(limit)));
    d.add(StaticText::new(Rect::new(32, 4, 62, 5), "1–255; можно ввести $1F"));
    let rights = d.add(Cluster::multi_check_boxes(Rect::new(3, 7, 28, 10), &["~Ч~тение", "~З~апись", "~У~даление"], 3, cf::TWO_BITS, " +-"));
    d.add(Label::new(Rect::new(2, 6, 25, 7), "~П~рава", Some(rights)));
    d.add(StaticText::new(Rect::new(30, 7, 62, 10), "[ ] наследовать\n[+] разрешить\n[-] запретить"));
    let scroll = d.add(ScrollBar::new(Rect::new(62, 12, 63, 16)));
    let notes = d.add(Memo::new(Rect::new(3, 12, 62, 16), None, Some(scroll)));
    d.add(Label::new(Rect::new(2, 11, 25, 12), "~К~омментарий", Some(notes)));
    d.add(Button::new(Rect::new(16, 18, 32, 20), "Прим~е~нить", cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(36, 18, 50, 20), "Отмена", cm::CANCEL, bf::NORMAL));
    // NO_TRANSFER исключает список вариантов Combo из данных; выбор хранится в InputLine.
    d.set_data(&model.data());
    d.select(environment);
    d
}

struct App(Settings);

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(CM_SETTINGS) {
            ev.clear();
            let (command, dialog) = app.exec_dialog(settings_dialog(&self.0));
            self.0.apply(command, &dialog);
            if command == cm::OK {
                message_box_rect(app, Rect::new(0, 0, 64, 18), &self.0.describe(), mf::INFORMATION | mf::OK_BUTTON, true);
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let status =
        vec![StatusDef::all(vec![StatusItem::new("~F2~ Настройки", kb::F2, CM_SETTINGS), StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    app.put_event(Event::command_event(CM_SETTINGS));
    app.run(&mut App(Settings::default()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn roundtrip_and_cancel() {
        let original = Settings::default();
        let edited =
            Settings { environment: "production".into(), limit: 31, rights: 2 | (1 << 4), notes: "Первая\nВторая 👩‍💻".into() };
        let d = settings_dialog(&edited);
        let mut model = original.clone();
        model.apply(cm::CANCEL, &d);
        assert_eq!(model, original);
        model.apply(cm::OK, &d);
        assert_eq!(model, edited);
        assert!(model.describe().contains("Удаление: разрешить"));
    }

    #[test]
    fn keyboard_selection_and_numeric_input() {
        let mut backend = HeadlessBackend::new(80, 25);
        for key in [KeyEvent::new(Key::Down, Mods::NONE), KeyEvent::new(Key::End, Mods::NONE), kb::ENTER, kb::TAB] {
            backend.push_key(key);
        }
        for c in "$1F".chars() {
            backend.push_key(KeyEvent::new(Key::Char(c), Mods::NONE));
        }
        backend.push_key(kb::TAB);
        backend.push_key(KeyEvent::new(Key::Char(' '), Mods::NONE));
        backend.push_key(kb::ENTER);
        let mut app = Program::new(Box::new(backend), None, None);
        let (command, dialog) = app.exec_dialog(settings_dialog(&Settings::default()));
        assert_eq!(command, cm::OK);
        let mut model = Settings::default();
        model.apply(command, &dialog);
        assert_eq!(model.environment, "staging");
        assert_eq!(model.limit, 31);
        assert_eq!(model.rights & 3, 0);
    }
}
