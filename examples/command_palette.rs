//! Палитра команд (`CommandPalette`): поиск любой команды по названию.
//!
//! Запуск: `cargo run --example command_palette`
//!
//! ```text
//!  Файл  Правка  Окно  Справка
//! ░░░░░░░░╔═[■]═══════════ Команды ═══════════════╗░░░░░░░░░░░░░░░░
//! ░░░░░░░░║ › сх                                  ║░░░░░░░░░░░░░░░░
//! ░░░░░░░░║──────────────────────────────── 3 / 14║░░░░░░░░░░░░░░░░
//! ░░░░░░░░║ Файл › Сохранить                   F2 ║░░░░░░░░░░░░░░░░
//! ░░░░░░░░║ Файл › Сохранить как…                 ║░░░░░░░░░░░░░░░░
//! ░░░░░░░░║ Окно › Расположить › Мозаикой         ║░░░░░░░░░░░░░░░░
//! ░░░░░░░░╚═══════════════════════════════════════╝░░░░░░░░░░░░░░░░
//!  Ctrl+P Команды  Ctrl+G Перейти к окну  Alt+X Выход
//! ```
//!
//! Что показывает пример:
//!
//! * **стандартная палитра** — одна строка в строке состояния с командой
//!   `cm::COMMAND_PALETTE`. Программа сама соберёт команды из меню и
//!   строки состояния, откроет палитру и выполнит выбранную команду —
//!   обработчик приложения получит её так же, как от пункта меню;
//! * **запрещённые команды** в палитру не попадают: «Вставить» появится
//!   только после «Копировать»;
//! * **своя палитра** — [`CommandPalette::open_with`] со своим списком:
//!   Ctrl+G показывает открытые окна, Enter переходит к выбранному;
//! * журнал выполненных команд — окно внизу.
//!
//! В палитре: набирайте часть названия («схр», «мзк» — буквы по порядку,
//! не обязательно подряд; можно и в другой раскладке), ↑/↓ — выбор,
//! Enter — выполнить, Esc — закрыть. Недавние команды стоят первыми.

use tvision::*;

// ======================================================================
// Команды примера
// ======================================================================

/// Свои команды — от 100 до 255: такие можно запрещать (`disable_command`).
const CM_ABOUT: u16 = 100;
/// Открыть палитру «Перейти к окну».
const CM_GOTO_WINDOW: u16 = 101;
/// Команды «перейти к окну № n» для своей палитры: 1000 + n. Номера выше
/// 255 запретить нельзя, и они не пересекаются с командами меню.
const CM_WINDOW_BASE: u16 = 1000;

// ======================================================================
// Меню и строка состояния — из них палитра и берёт команды
// ======================================================================

fn menu() -> Menu {
    Menu::new()
        .submenu(
            "~Ф~айл",
            Menu::new()
                .item_key("~Н~овый", cm::NEW, kb::ctrl('N'), "Ctrl+N")
                .item_key("~О~ткрыть…", cm::OPEN, kb::F3, "F3")
                .item_key("~С~охранить", cm::SAVE, kb::f(2), "F2")
                .item("Сохранить ~к~ак…", cm::SAVE_AS)
                .separator()
                .item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
        )
        .submenu(
            "~П~равка",
            Menu::new()
                .item("~О~тменить", cm::UNDO)
                .separator()
                .item("~В~ырезать", cm::CUT)
                .item("~К~опировать", cm::COPY)
                .item("В~с~тавить", cm::PASTE),
        )
        .submenu(
            "~О~кно",
            Menu::new()
                // Вложенное подменю: в палитре — «Окно › Расположить › Мозаикой».
                .submenu("~Р~асположить", Menu::new().item("~М~озаикой", cm::TILE).item("~К~аскадом", cm::CASCADE))
                .item_key("~С~ледующее", cm::NEXT, kb::F6, "F6")
                .item_key("~З~акрыть", cm::CLOSE, kb::ALT_F3, "Alt+F3"),
        )
        .submenu(
            "~С~правка",
            Menu::new()
                // Палитру можно открыть и из меню — это обычная команда.
                .item_key("~П~алитра команд", cm::COMMAND_PALETTE, kb::ctrl('P'), "Ctrl+P")
                .item("~О~ программе", CM_ABOUT),
        )
}

fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![
        // Вот и всё подключение палитры: клавиша → `cm::COMMAND_PALETTE`.
        StatusItem::new("~Ctrl+P~ Команды", kb::ctrl('P'), cm::COMMAND_PALETTE),
        // А это — своя палитра, её открывает обработчик приложения.
        StatusItem::new("~Ctrl+G~ Перейти к окну", kb::ctrl('G'), CM_GOTO_WINDOW),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
        // Пункты без текста не видны, но клавиши работают.
        StatusItem::new("", kb::F10, cm::MENU),
    ])]
}

// ======================================================================
// Приложение
// ======================================================================

/// Обработчик приложения.
struct App {
    /// Терминал журнала (в окне внизу экрана).
    log: ViewId,
    /// Номер следующего нового документа.
    next_doc: u32,
    /// Открытые документы: id окна и заголовок (для «Перейти к окну»).
    docs: Vec<(ViewId, String)>,
}

impl App {
    /// Создать окно журнала внизу рабочего стола.
    fn new(app: &mut Program) -> Self {
        let size = app.desktop().vs().size;
        let mut w = Window::new(Rect::new(0, size.y - 8, size.x, size.y), "Журнал команд", 0);
        let sb = w.standard_scroll_bar(true);
        let log = w.add(Terminal::new(Rect::new(1, 1, size.x - 1, 7), None, Some(sb), 500));
        app.insert_window(w);
        let a = App { log, next_doc: 1, docs: Vec::new() };
        a.write(app, "Нажмите Ctrl+P и начните вводить название команды.");
        a
    }

    /// Строка в журнал.
    fn write(&self, app: &mut Program, text: &str) {
        if let Some(t) = app.find_mut::<Terminal>(self.log) {
            t.write_line(text);
        }
    }

    /// Название команды для журнала: берём его из того же списка, что
    /// показывает палитра, — так не нужно дублировать названия.
    /// (`CommandPalette::collect(app)` дал бы то же самое, но только для
    /// разрешённых сейчас команд.)
    fn name_of(command: u16) -> String {
        commands_from_menu(&menu())
            .into_iter()
            .chain(commands_from_status(&status()))
            .find(|c| c.command == command)
            .map(|c| c.label())
            .unwrap_or_else(|| format!("команда {command}"))
    }

    /// Новый «документ» — пустое окно с номером.
    fn new_document(&mut self, app: &mut Program) {
        let n = self.next_doc;
        self.next_doc += 1;
        let title = format!("Документ {n}");
        // Окна — лесенкой, чтобы не закрывали друг друга полностью.
        let off = ((n - 1) % 8) as i32 * 2;
        let mut w = Window::new(Rect::new(2 + off, 1 + off / 2, 42 + off, 11 + off / 2), &title, n as i16);
        w.add(StaticText::new(Rect::new(2, 2, 38, 6), "Пустой документ. Ctrl+G — перейти к другому окну, Ctrl+P — все команды."));
        let id = app.insert_window(w);
        self.docs.push((id, title));
    }

    /// Своя палитра: список открытых окон-документов.
    fn goto_window(&mut self, app: &mut Program) {
        // Закрытые окна выбрасываем из списка.
        self.docs.retain(|(id, _)| app.desktop().group.child(*id).is_some());
        // Каждому окну — своя «команда»: CM_WINDOW_BASE + номер в списке.
        // Раздел оставляем пустым, а в подписи клавиши покажем номер окна.
        let items: Vec<PaletteCommand> = self
            .docs
            .iter()
            .enumerate()
            .map(|(i, (_, title))| PaletteCommand::new(title, CM_WINDOW_BASE + i as u16).key(&format!("№{}", i + 1)))
            .collect();
        if items.is_empty() {
            self.write(app, "Окон нет — создайте документ: Ctrl+N.");
            return;
        }
        if let Some(c) = CommandPalette::open_with(app, items) {
            let (id, title) = self.docs[(c - CM_WINDOW_BASE) as usize].clone();
            // `focus` выбирает окно на рабочем столе и поднимает его наверх.
            app.focus(id);
            self.write(app, &format!("→ {title}"));
        }
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        let Some(c) = ev.command() else { return };
        // Записываем в журнал всё, что дошло до приложения, — в том числе
        // команды, выбранные в палитре: для программы они ничем не
        // отличаются от пунктов меню.
        if c != cm::COMMAND_PALETTE {
            let name = Self::name_of(c);
            self.write(app, &format!("Выполнено: {name}"));
        }
        match c {
            cm::NEW => self.new_document(app),
            // «Копировать» разрешает «Вставить»: после этого «Вставить»
            // появится и в меню (станет доступным), и в палитре.
            cm::COPY => {
                app.enable_command(cm::PASTE);
                self.write(app, "Теперь доступна команда «Вставить».");
            }
            CM_GOTO_WINDOW => self.goto_window(app),
            CM_ABOUT => {
                message_box(app, "Пример палитры команд tvision-rs.\nCtrl+P — все команды.", mf::INFORMATION | mf::OK_BUTTON);
            }
            // `cm::COMMAND_PALETTE` не трогаем (не вызываем `ev.clear()`):
            // тогда палитру откроет программа. Свою палитру можно было бы
            // открыть и здесь — тогда событие нужно «съесть».
            _ => return,
        }
        ev.clear();
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let mut app = Program::with_terminal(Some(menu()), Some(status()))?;
    // Буфер «пуст» — вставлять нечего. Запрещённых команд нет в палитре.
    app.disable_command(cm::PASTE);
    let mut handler = App::new(&mut app);
    handler.new_document(&mut app);
    app.run(&mut handler);
    Ok(())
}

// ======================================================================
// Проверка на «невидимом» терминале: `cargo test --example command_palette`
// ======================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    /// Нажатия: Ctrl+буква, затем текст, затем Enter.
    fn typed(b: &mut HeadlessBackend, ctrl: char, text: &str) {
        b.push_key(kb::ctrl(ctrl));
        for c in text.chars() {
            b.push_key(KeyEvent::new(Key::Char(c), Mods::NONE));
        }
        b.push_key(kb::ENTER);
    }

    /// Запустить программу на заданном вводе и вернуть её и обработчик.
    fn run(input: impl FnOnce(&mut HeadlessBackend)) -> (Program, App) {
        let mut b = HeadlessBackend::new(80, 25);
        input(&mut b);
        let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
        app.disable_command(cm::PASTE);
        let mut h = App::new(&mut app);
        app.pump(&mut h);
        app.redraw();
        (app, h)
    }

    fn log_text(app: &Program, h: &App) -> String {
        app.find::<Terminal>(h.log).unwrap().lines().cloned().collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn palette_runs_command_from_menu() {
        // Ctrl+P, «нов», Enter → «Файл › Новый» → новое окно.
        let (app, h) = run(|b| typed(b, 'P', "нов"));
        assert_eq!(h.docs.len(), 1);
        assert!(log_text(&app, &h).contains("Выполнено: Файл › Новый"), "{}", log_text(&app, &h));
        assert!(app.screen_text().contains("Документ 1"));
    }

    #[test]
    fn disabled_command_appears_after_enabling() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), Some(menu()), Some(status()));
        app.disable_command(cm::PASTE);
        let has_paste = |app: &Program| CommandPalette::collect(app).iter().any(|c| c.command == cm::PASTE);
        assert!(!has_paste(&app));
        app.enable_command(cm::PASTE);
        assert!(has_paste(&app));
    }

    #[test]
    fn goto_window_palette() {
        // Три документа (Ctrl+N ×3), затем Ctrl+G, «2», Enter.
        let (app, h) = run(|b| {
            for _ in 0..3 {
                b.push_key(kb::ctrl('N'));
            }
            typed(b, 'G', "2");
        });
        assert_eq!(h.docs.len(), 3);
        assert!(log_text(&app, &h).contains("→ Документ 2"), "{}", log_text(&app, &h));
        // Окно «Документ 2» стало текущим на рабочем столе.
        let cur = app.desktop().group.current_view().map(|v| v.vs().id);
        assert_eq!(cur, Some(h.docs[1].0));
    }
}
