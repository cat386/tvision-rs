//! Вкладки (`TabView`): диалог «Параметры» из нескольких страниц.
//!
//! Запуск: `cargo run --example tabs`
//!
//! ```text
//! ╔═[■]═══════════════════════ Параметры ══════════════════════════╗
//! ║                                                                ║
//! ║  Общие │ Редактор │ Оформление │ Эксперименты │                ║
//! ║ ═══════┴──────────┴────────────┴──────────────┴─────────────── ║
//! ║  ~И~мя пользователя: [Гость                         ]          ║
//! ║  ~К~аталог проектов: [~/projects                    ]          ║
//! ║   [X] Сохранять сеанс при выходе                               ║
//! ║   [ ] Показывать советы при запуске                            ║
//! ║                                                                ║
//! ║  Вкладка: Общие      Ctrl+PgUp/PgDn, Alt+буква — вкладки       ║
//! ║                                  [  OK  ]  [ Отмена ]          ║
//! ╚════════════════════════════════════════════════════════════════╝
//! ```
//!
//! Что показывает пример:
//!
//! * как построить вкладки и разложить элементы по страницам;
//! * как заполнить элементы перед показом и прочитать их после — по id,
//!   где бы элемент ни лежал (поиск идёт по всему дереву, в том числе
//!   внутри страниц вкладок);
//! * как запретить вкладку (`set_tab_disabled`);
//! * как своё представление узнаёт о смене вкладки из сообщения
//!   `cm::TAB_CHANGED` (строка «Вкладка: …» внизу диалога).
//!
//! Клавиши в диалоге: Ctrl+PgDn / Ctrl+PgUp — следующая / предыдущая
//! вкладка, Alt+О / Alt+Р / Alt+Ф — вкладка по горячей букве, Tab — по
//! элементам страницы и дальше к кнопкам, мышь — щелчок по заголовку или
//! колесо над заголовками.
//!
//! Вне диалога: F2 — открыть «Параметры», Alt+X — выход.

use tvision::*;

// ======================================================================
// Команды
// ======================================================================

/// Открыть диалог «Параметры». Номера своих команд берём от 100 до 255
/// (их можно запрещать) — так советует руководство.
const CM_SETTINGS: u16 = 100;

// ======================================================================
// Данные: то, что редактирует диалог
// ======================================================================

/// Параметры программы. Диалог получает их копию, а после «OK»
/// возвращает изменённую.
#[derive(Clone, Debug, PartialEq)]
struct Settings {
    /// Имя пользователя (вкладка «Общие»).
    user: String,
    /// Каталог проектов (вкладка «Общие»).
    projects: String,
    /// Флажки вкладки «Общие»: бит 0 — сохранять сеанс, бит 1 — советы.
    general_flags: u32,
    /// Ширина табуляции: номер переключателя 0 → 2, 1 → 4, 2 → 8.
    tab_size: u32,
    /// Флажки редактора: бит 0 — автоотступ, бит 1 — перенос, бит 2 — подсветка.
    editor_flags: u32,
    /// Тема: номер переключателя («Классическая», «Тёмная», «Светлая»).
    theme: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { user: "Гость".into(), projects: "~/projects".into(), general_flags: 0b01, tab_size: 1, editor_flags: 0b101, theme: 0 }
    }
}

/// Ширина табуляции по номеру переключателя.
fn tab_width(choice: u32) -> u32 {
    [2, 4, 8].get(choice as usize).copied().unwrap_or(4)
}

/// Названия тем — для переключателей и для итогового сообщения.
const THEMES: [&str; 3] = ["Классическая", "Тёмная", "Светлая"];

// ======================================================================
// Своё представление: строка «Вкладка: …»
// ======================================================================

/// Строка внизу диалога, которая показывает заголовок текущей вкладки.
///
/// Она ничего не знает о вкладках заранее: вкладки при смене страницы
/// рассылают **владельцу** (диалогу) сообщение `cm::TAB_CHANGED`, а
/// владелец раздаёт его всем своим детям — и этой строке тоже. В
/// сообщении — `Info::Text { id, text }`: id вкладок (чтобы отличить
/// одни вкладки от других, если их в диалоге несколько) и заголовок.
struct TabHint {
    vs: ViewState,
    /// Какие вкладки слушать.
    tabs: ViewId,
    /// Заголовок текущей вкладки.
    title: String,
}

impl TabHint {
    fn new(bounds: Rect, tabs: ViewId, first_title: &str) -> Self {
        TabHint { vs: ViewState::new(bounds), tabs, title: first_title.to_string() }
    }
}

impl View for TabHint {
    // Обязательные методы `vs`, `vs_mut`, `as_any`… — макросом.
    tvision::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        // Цвет 1 нашей палитры (см. `palette` ниже) — обычный текст.
        let attr = dc.color(1);
        dc.fill(self.vs.extent(), ' ', attr);
        dc.write_str(0, 0, &format!("Вкладка: {}", self.title), attr);
        // Подсказка по клавишам — справа.
        let hint = "Ctrl+PgUp/PgDn, Alt+буква — вкладки";
        let x = self.vs.size.x - text::str_width(hint) as i32;
        if x > 20 {
            dc.write_str(x, 0, hint, attr);
        }
    }

    /// Палитра как у `StaticText`: один цвет — «текст диалога».
    fn palette(&self) -> &'static [u8] {
        color::palettes::STATIC_TEXT
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        // Ловим только своё сообщение и только от «своих» вкладок.
        if let Some(Message { command: cm::TAB_CHANGED, info: Info::Text { id, text } }) = ev.broadcast() {
            if *id == self.tabs {
                self.title = text.clone();
                // Событие не «съедаем» (`ev.clear()`): сообщение могут
                // ждать и другие представления.
            }
        }
    }
}

// ======================================================================
// Диалог
// ======================================================================

/// Id элементов, из которых после «OK» читаются параметры. Элементы лежат
/// на разных страницах, но искать их можно прямо в диалоге:
/// `Group::find` обходит всё дерево, заходя и во вкладки, и в страницы.
struct Ids {
    tabs: ViewId,
    user: ViewId,
    projects: ViewId,
    general_flags: ViewId,
    tab_size: ViewId,
    editor_flags: ViewId,
    theme: ViewId,
}

/// Построить диалог «Параметры», заполнив его значениями `s`.
fn settings_dialog(s: &Settings) -> (Dialog, Ids) {
    // Диалог 66 × 17 по центру экрана.
    let mut d = Dialog::centered(66, 17, "Параметры");

    // ---- Вкладки ------------------------------------------------------
    // Прямоугольник — в координатах диалога (рамка занимает строку 0 и
    // столбец 0). Первые две строки вкладок — шапка: заголовки и линия.
    // Остальное — страница. Её размер подскажет `page_size()`.
    let mut tabs = TabView::new(Rect::new(2, 2, 64, 12));
    let page_w = tabs.page_size().x;

    // ---- Страница 1: «Общие» -----------------------------------------
    // `add_tab` возвращает номер вкладки, `page_mut` — её страницу
    // (обычную группу). Координаты на странице отсчитываются от её левого
    // верхнего угла, то есть от первой строки под линией.
    let general = tabs.add_tab("~О~бщие");
    let page = tabs.page_mut(general);
    // Строка ввода и подпись к ней. Подпись знает id строки: щелчок по
    // подписи или Alt+И переводит фокус в строку.
    let mut user = InputLine::new(Rect::new(21, 0, page_w - 2, 1), 60);
    user.set_text(&s.user);
    let user = page.add(user);
    page.add(Label::new(Rect::new(1, 0, 21, 1), "~И~мя пользователя:", Some(user)));
    let mut projects = InputLine::new(Rect::new(21, 1, page_w - 2, 2), 200);
    projects.set_text(&s.projects);
    let projects = page.add(projects);
    page.add(Label::new(Rect::new(1, 1, 21, 2), "~К~аталог проектов:", Some(projects)));
    // Флажки: значение — битовая маска, задаётся через `set_data`.
    let mut flags = CheckBoxes::check_boxes(Rect::new(2, 3, page_w - 2, 5), &["Сохранять ~с~еанс при выходе", "Показывать советы при ~з~апуске"]);
    flags.set_data(&Value::U32(s.general_flags));
    let general_flags = page.add(flags);

    // ---- Страница 2: «Редактор» --------------------------------------
    let editor = tabs.add_tab("~Р~едактор");
    let page = tabs.page_mut(editor);
    page.add(StaticText::new(Rect::new(1, 0, 20, 1), "Табуляция:"));
    // Переключатели: значение — номер выбранного.
    let mut tab_size = RadioButtons::radio_buttons(Rect::new(1, 1, 20, 4), &["~2~ пробела", "~4~ пробела", "~8~ пробелов"]);
    tab_size.set_data(&Value::U32(s.tab_size));
    let tab_size = page.add(tab_size);
    page.add(StaticText::new(Rect::new(23, 0, 50, 1), "Правка:"));
    let mut ed = CheckBoxes::check_boxes(Rect::new(23, 1, page_w - 2, 4), &["~А~втоотступ", "~П~еренос длинных строк", "П~о~дсветка синтаксиса"]);
    ed.set_data(&Value::U32(s.editor_flags));
    let editor_flags = page.add(ed);

    // ---- Страница 3: «Оформление» ------------------------------------
    let look = tabs.add_tab("О~ф~ормление");
    let page = tabs.page_mut(look);
    page.add(StaticText::new(Rect::new(1, 0, 30, 1), "Тема:"));
    let mut theme = RadioButtons::radio_buttons(Rect::new(1, 1, 30, 4), &THEMES);
    theme.set_data(&Value::U32(s.theme));
    let theme = page.add(theme);
    page.add(StaticText::new(
        Rect::new(32, 1, page_w - 1, 5),
        "Страница — обычная группа: на неё можно положить любые элементы, \
         в том числе раскладку (Group::set_layout).",
    ));

    // ---- Страница 4: запрещённая --------------------------------------
    // Запрещённую вкладку видно, но выбрать нельзя: её пропускают
    // Ctrl+PgUp/PgDn, на неё не действуют щелчок и горячая буква.
    let lab = tabs.add_tab("~Э~ксперименты");
    tabs.page_mut(lab).add(StaticText::new(Rect::new(1, 0, 40, 1), "Скоро здесь что-нибудь будет."));
    tabs.set_tab_disabled(lab, true);

    // Вкладки — в диалог. Порядок вставки = порядок перехода по Tab:
    // сначала вкладки (и элементы их страниц), потом кнопки.
    let tabs_id = d.add(tabs);

    // ---- Низ диалога -------------------------------------------------
    d.add(TabHint::new(Rect::new(2, 12, 64, 13), tabs_id, "Общие"));
    d.add(Button::new(Rect::new(38, 14, 48, 16), "O~K~", cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(50, 14, 62, 16), "Отмена", cm::CANCEL, bf::NORMAL));
    // Фокус — во вкладки (иначе он остался бы на первом вставленном
    // элементе, а это и есть вкладки, — но явно понятнее).
    d.select(tabs_id);

    (d, Ids { tabs: tabs_id, user, projects, general_flags, tab_size, editor_flags, theme })
}

/// Прочитать параметры из закрытого диалога.
fn read_settings(d: &Dialog, ids: &Ids) -> Settings {
    let g = &d.win.group;
    // Строки ввода — через `text()`, флажки и переключатели — через
    // `get_data()` (там `Value::U32`).
    let text = |id| g.find::<InputLine>(id).map(|i| i.text()).unwrap_or_default();
    let bits = |id| g.view(id).and_then(|v| v.get_data().as_u32()).unwrap_or(0);
    Settings {
        user: text(ids.user),
        projects: text(ids.projects),
        general_flags: bits(ids.general_flags),
        tab_size: bits(ids.tab_size),
        editor_flags: bits(ids.editor_flags),
        theme: bits(ids.theme),
    }
}

/// Показать диалог и, если нажали «OK», вернуть новые параметры.
fn edit_settings(app: &mut Program, s: &Settings) -> Option<Settings> {
    let (d, ids) = settings_dialog(s);
    // `exec_dialog` — модальный цикл: вернётся, когда диалог закроют.
    // Вторым значением возвращается сам диалог — из него читаем данные.
    let (cmd, d) = app.exec_dialog(d);
    // Какая вкладка была открыта — тоже можно узнать (например, чтобы
    // в следующий раз открыть диалог на ней же через `set_active`).
    let _last_tab = d.win.group.find::<TabView>(ids.tabs).map(|t| t.active());
    (cmd == cm::OK).then(|| read_settings(&d, &ids))
}

// ======================================================================
// Приложение
// ======================================================================

/// Обработчик приложения: хранит параметры и открывает диалог.
struct App {
    settings: Settings,
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(CM_SETTINGS) {
            ev.clear();
            if let Some(s) = edit_settings(app, &self.settings) {
                self.settings = s;
                // Покажем, что получилось.
                let s = &self.settings;
                let msg = format!(
                    "Имя: {}\nКаталог: {}\nТабуляция: {}, тема: {}",
                    s.user,
                    s.projects,
                    tab_width(s.tab_size),
                    THEMES.get(s.theme as usize).unwrap_or(&"?")
                );
                message_box(app, &msg, mf::INFORMATION | mf::OK_BUTTON);
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    // Встроенные надписи библиотеки («Отмена», «Информация») — по-русски.
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~Ф~айл",
        Menu::new().item_key("~П~араметры…", CM_SETTINGS, kb::f(2), "F2").separator().item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Параметры", kb::f(2), CM_SETTINGS),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
        StatusItem::new("", kb::F10, cm::MENU),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    // Сразу открываем диалог: пример о нём.
    app.put_event(Event::command_event(CM_SETTINGS));
    app.run(&mut App { settings: Settings::default() });
    Ok(())
}

// ======================================================================
// Проверка на «невидимом» терминале: `cargo test --example tabs`
// ======================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    fn key(k: Key, m: Mods) -> KeyEvent {
        KeyEvent::new(k, m)
    }

    /// Программа с открытым (немодально, чтобы тест мог посылать события
    /// по одному) диалогом параметров.
    fn open() -> (Program, ViewId, Ids) {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let (d, ids) = settings_dialog(&Settings::default());
        let did = app.insert_window(d);
        (app, did, ids)
    }

    fn press(app: &mut Program, k: KeyEvent) {
        app.handle(Event::KeyDown(k), None);
    }

    #[test]
    fn pages_switch_and_hint_follows() {
        let (mut app, _, _) = open();
        app.redraw();
        let s = app.screen_text();
        println!("{s}");
        assert!(s.contains("Общие │ Редактор │ Оформление │ Эксперименты"), "{s}");
        assert!(s.contains("Имя пользователя") && !s.contains("Табуляция"), "{s}");
        // Ctrl+PgDn — «Редактор»; подсказка внизу получила сообщение.
        press(&mut app, key(Key::PgDn, Mods::CTRL));
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Табуляция") && s.contains("Вкладка: Редактор"), "{s}");
        // Alt+Ф — «Оформление»; ещё Ctrl+PgDn — запрещённые «Эксперименты»
        // пропускаются, по кругу снова «Общие».
        press(&mut app, key(Key::Char('ф'), Mods::ALT));
        press(&mut app, key(Key::PgDn, Mods::CTRL));
        app.redraw();
        assert!(app.screen_text().contains("Вкладка: Общие"));
    }

    #[test]
    fn edits_on_several_pages_are_read_back() {
        let (mut app, did, ids) = open();
        // На «Общих» фокус в строке имени: стираем и пишем своё.
        press(&mut app, key(Key::End, Mods::NONE));
        for _ in 0..10 {
            press(&mut app, key(Key::Backspace, Mods::NONE));
        }
        for c in "Анна".chars() {
            press(&mut app, key(Key::Char(c), Mods::NONE));
        }
        // «Оформление» → переключатель тем: стрелка вниз — «Тёмная».
        press(&mut app, key(Key::Char('ф'), Mods::ALT));
        press(&mut app, key(Key::Down, Mods::NONE));
        let d = app.find::<Dialog>(did).unwrap();
        let s = read_settings(d, &ids);
        assert_eq!(s.user, "Анна");
        assert_eq!(s.theme, 1);
        // Остальное — как было.
        assert_eq!(s.tab_size, Settings::default().tab_size);
        assert_eq!(s.projects, Settings::default().projects);
    }
}
