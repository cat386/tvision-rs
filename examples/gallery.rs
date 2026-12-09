//! Галерея новых виджетов: всё, что появилось в библиотеке после вкладок,
//! разделителей и палитры команд, — в одном окне с пятью вкладками.
//!
//! Запуск: `cargo run --example gallery`
//!
//! ```text
//! ╔═[■]════════════════════ Галерея виджетов ═══════════════════════════╗
//! ║  Ввод │ Графики │ Навигация │ Байты и текст │                       ║
//! ║ ══════┴─────────┴───────────┴───────────────┴────────────────────── ║
//! ║  Город:     [Мос|ква          ]          ‹   Декабрь 2026   ›       ║
//! ║  Пароль:    [••••••          ] [Показать] Пн Вт Ср Чт Пт Сб Вс      ║
//! ║  Дата:      [03.12.2026   ▼]               1  2  3  4  5  6         ║
//! ║  Громкость: ━━━━━━━━━━●──────────  50%    7  8  9 10 11 12 13       ║
//! ║  Событие: громкость 50%                                             ║
//! ╚═════════════════════════════════════════════════════════════════════╝
//! ```
//!
//! Что показывает пример (по вкладкам):
//!
//! * **Ввод** — автодополнение в строке ввода (бледное продолжение, → или
//!   End — принять, ↑ ↓ — другой вариант), поле пароля (`•`, копирование
//!   запрещено) с кнопкой «Показать», поле даты с выпадающим календарём,
//!   отдельный календарь и ползунок;
//! * **Графики** — «искра» загрузки, которую каждые 300 мс пополняет
//!   **таймер** (`ctx.start_repeating_timer`), столбчатая диаграмма и
//!   индикатор занятости;
//! * **Навигация** — «хлебные крошки» и всплывающие уведомления четырёх
//!   видов; над кнопками есть **подсказки** — задержите на них мышь;
//! * **Байты и текст** — шестнадцатеричный просмотр с правкой и сравнение
//!   двух текстов (F8 / Shift+F8 — к следующему / предыдущему изменению).
//!   «Прочитать» показывает байты и позиции правок без записи на диск.
//!
//! Внизу вкладок «Ввод» и «Навигация» — строка «Событие: …»: она ловит
//! сообщения, которые виджеты рассылают владельцу (`SLIDER_CHANGED`,
//! `DATE_CHANGED`, `BREADCRUMB_SELECTED`), и показывает последнее.
//!
//! Клавиши: Ctrl+PgUp / Ctrl+PgDn — вкладки, F2 — открыть галерею снова,
//! Ctrl+P — палитра команд, Alt+X — выход.

use std::time::Duration;

use tvision::*;

// ======================================================================
// Команды
// ======================================================================

/// Открыть галерею (если её закрыли).
const CM_GALLERY: u16 = 100;
/// Показать / скрыть пароль.
const CM_REVEAL: u16 = 101;
/// Остановить / запустить индикатор занятости.
const CM_SPIN: u16 = 102;
/// Демо мастера по шагам.
const CM_WIZARD_DEMO: u16 = 103;
/// Демо монохромного выбора цвета.
const CM_MONO_DEMO: u16 = 104;
const CM_HEX_DATA: u16 = 105;
/// Уведомления: `CM_TOAST + 0` — сведения, `+ 1` — успех,
/// `+ 2` — предупреждение, `+ 3` — ошибка.
const CM_TOAST: u16 = 110;

// ======================================================================
// Своё представление 1: строка «Событие: …»
// ======================================================================

/// Строка, которая показывает последнее сообщение от виджетов страницы.
///
/// Виджеты не знают о ней: ползунок, поле даты и крошки рассылают
/// сообщения своему **владельцу** (странице вкладок), а владелец раздаёт
/// их всем детям — и этой строке тоже. Так можно связать элементы, не
/// храня ссылок друг на друга.
struct EventLog {
    vs: ViewState,
    text: String,
}

impl EventLog {
    fn new(bounds: Rect) -> Self {
        EventLog { vs: ViewState::new(bounds), text: "—".into() }
    }
}

impl View for EventLog {
    tvision::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let attr = dc.color(1);
        dc.fill(self.vs.extent(), ' ', attr);
        dc.write_str(0, 0, &format!("Событие: {}", self.text), attr);
    }

    /// Цвет — как у статического текста диалога.
    fn palette(&self) -> &'static [u8] {
        color::palettes::STATIC_TEXT
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        let Some(m) = ev.broadcast() else { return };
        // В каждом сообщении — свой вид `Info`: смотрим и на команду, и на данные.
        self.text = match (m.command, &m.info) {
            (cm::SLIDER_CHANGED, Info::Progress { value, .. }) => format!("громкость {value}%"),
            (cm::DATE_CHANGED, Info::Text { text, .. }) => format!("выбрана дата {text}"),
            (cm::BREADCRUMB_SELECTED, Info::Progress { value, .. }) => format!("переход к сегменту №{}", value + 1),
            (cm::PROPGRID_VALUE_CHANGED, Info::Text { text, .. }) => format!("свойство «{text}» изменено"),
            (cm::SPINBOX_CHANGED, Info::Progress { value, .. }) => format!("счётчик {value}"),
            (cm::RATING_CHANGED, Info::Progress { value, .. }) => format!("оценка {value}"),
            _ => return,
        };
        // Сообщение не гасим (`ev.clear()` не зовём): его могут ждать и другие.
    }
}

// ======================================================================
// Своё представление 2: «живой» график на таймере
// ======================================================================

/// График загрузки: каждые 300 мс таймер присылает `cm::TIMER`, и график
/// добавляет новое значение. Рисует его встроенная [`Sparkline`] — своё
/// представление просто держит её внутри и передаёт ей рисование.
struct LoadMeter {
    vs: ViewState,
    spark: Sparkline,
    /// Состояние генератора псевдослучайных чисел (xorshift).
    seed: u32,
    /// Последнее значение «загрузки».
    level: f64,
}

impl LoadMeter {
    fn new(bounds: Rect) -> Self {
        // Шкала 0–100 постоянная: иначе график «прыгал» бы под наибольшее значение.
        let spark = Sparkline::new(bounds).with_range(0.0, 100.0);
        let mut m = LoadMeter { vs: ViewState::new(bounds), spark, seed: 0x9E37_79B9, level: 40.0 };
        // Чтобы график не был пустым при открытии, заполним его «историей».
        for _ in 0..bounds.width() {
            let v = m.next_value();
            m.spark.push(v);
        }
        m
    }

    /// Следующее значение: случайное блуждание в пределах 0–100.
    fn next_value(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let step = (self.seed % 41) as f64 - 20.0;
        self.level = (self.level + step).clamp(2.0, 100.0);
        self.level
    }
}

impl View for LoadMeter {
    tvision::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        // `dc` уже настроен на наш прямоугольник и нашу палитру
        // (`CHART_PALETTE`), так что встроенный график рисует «как у себя».
        self.spark.draw(dc);
    }

    fn palette(&self) -> &'static [u8] {
        CHART_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        // `cm::TIMER` приходит только тому, кто запустил таймер, — поэтому
        // номер таймера можно и не проверять (он в `Info::Int`).
        if matches!(ev.broadcast(), Some(m) if m.command == cm::TIMER) {
            let v = self.next_value();
            self.spark.push(v);
            ev.clear();
        }
    }

    /// Подсказка зависит от места: значение столбика под мышью.
    fn tooltip_at(&self, local: Point) -> Option<String> {
        let vals = self.spark.values();
        let w = self.vs.size.x as usize;
        // Значения прижаты вправо: столбик `x` — это значение `len - (w - x)`.
        let from_right = w.checked_sub(local.x as usize)?;
        let i = vals.len().checked_sub(from_right)?;
        Some(format!("Загрузка: {:.0}%", vals[i]))
    }

    /// Размер встроенного графика — вместе с нашим.
    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.spark.vs.set_bounds(bounds);
    }
}

// ======================================================================
// Галерея
// ======================================================================

/// Id элементов, которыми управляет обработчик приложения.
struct Ids {
    window: ViewId,
    password: ViewId,
    meter: ViewId,
    spinner: ViewId,
    toast_buttons: [ViewId; 4],
    city: ViewId,
    slider: ViewId,
    hex: ViewId,
    hex_status: ViewId,
    diff: ViewId,
}

/// Города для автодополнения.
const CITIES: [&str; 10] = ["Москва", "Мурманск", "Магадан", "Минск", "Самара", "Саратов", "Санкт-Петербург", "Казань", "Калуга", "Калининград"];

/// Тексты для сравнения на последней вкладке.
const OLD_TEXT: &str = "fn main() {\n    let имя = \"мир\";\n    println!(\"Привет, {имя}!\");\n}\n\n// Конец файла";
const NEW_TEXT: &str =
    "fn main() {\n    let имя = \"Turbo Vision\";\n    println!(\"Привет, {имя}!\");\n    println!(\"Пока!\");\n}\n\n// конец файла";

/// Построить окно-галерею. Это диалог (серые цвета), но **немодальный**:
/// его кнопки посылают команды обработчику приложения, а не закрывают окно.
fn gallery() -> (Dialog, Ids) {
    let mut d = Dialog::centered(78, 21, "Галерея виджетов");
    let mut tabs = TabView::new(Rect::new(2, 1, 76, 18));
    let w = tabs.page_size().x; // 74

    // ---- Вкладка 1: «Ввод» --------------------------------------------
    let p = tabs.add_tab("~В~вод");
    let page = tabs.page_mut(p);
    // Строка ввода с автодополнением: варианты — из списка; можно задать
    // и функцию (`with_completer`), например, поиск по базе.
    let city = page.add(InputLine::new(Rect::new(13, 0, 40, 1), 40).with_suggestions(&CITIES));
    page.add(Label::new(Rect::new(1, 0, 12, 1), "~Г~ород:", Some(city)));
    // Поле пароля: символы скрыты, в буфер обмена текст не попадает.
    let password = page.add(InputLine::new(Rect::new(13, 2, 34, 3), 32).password());
    page.add(Label::new(Rect::new(1, 2, 12, 3), "~П~ароль:", Some(password)));
    page.add(Button::new(Rect::new(35, 2, 47, 4), "Показать", CM_REVEAL, bf::NORMAL));
    // Поле даты: ↓, пробел или щелчок — выпадающий календарь.
    let date = page.add(DatePicker::new(Rect::new(13, 5, 28, 6), Date::today()));
    page.add(Label::new(Rect::new(1, 5, 12, 6), "~Д~ата:", Some(date)));
    // Ползунок 0–100 с шагом 1 (стрелки) и 10 (PgUp / PgDn).
    let slider = page.add(Slider::new(Rect::new(13, 7, 46, 8), 0, 100).with_value(50).with_step(1, 10).with_suffix("%"));
    page.add(Label::new(Rect::new(1, 7, 12, 8), "Г~р~омкость:", Some(slider)));
    let copies = page.add(SpinBox::new(Rect::new(13, 9, 22, 10), 1, 99).with_value(3));
    page.add(Label::new(Rect::new(1, 9, 12, 10), "~К~опий:", Some(copies)));
    // Календарь можно поставить и прямо в окно — без выпадающего поля.
    page.add(Calendar::new(Point::new(w - 23, 1), Date::today()));
    page.add(EventLog::new(Rect::new(1, 14, w - 1, 15)));

    // ---- Вкладка 2: «Графики» -----------------------------------------
    let p = tabs.add_tab("~Г~рафики");
    let page = tabs.page_mut(p);
    page.add(StaticText::new(Rect::new(1, 0, w - 1, 1), "Загрузка (таймер добавляет значение каждые 300 мс):"));
    let meter = page.add(LoadMeter::new(Rect::new(1, 1, w - 1, 4)));
    page.add(StaticText::new(Rect::new(1, 5, w - 1, 6), "Продажи по городам, млн ₽:"));
    page.add(
        BarChart::new(Rect::new(1, 6, 50, 11))
            .with_bars(&[("Москва", 12.5), ("Казань", 6.1), ("Самара", 4.8), ("Калуга", 2.2), ("Мурманск", 0.7)])
            .with_format(1, ""),
    );
    let spinner = page.add(Spinner::new(Rect::new(1, 12, 40, 13), "Синхронизация…"));
    page.add(Button::new(Rect::new(42, 11, 56, 13), "~Г~отово", CM_SPIN, bf::NORMAL));
    page.add(StaticText::new(Rect::new(1, 13, w - 1, 14), "CPU (Gauge, пороги 70% / 90%):"));
    page.add(Gauge::new(Rect::new(1, 14, w - 1, 15), 0, 100).with_value(82).with_thresholds(70, 90));
    page.add(StaticText::new(Rect::new(52, 5, w - 1, 7), "Оценка (← →,\nщелчок по звезде):"));
    page.add(Rating::new(Rect::new(52, 8, w - 1, 9), 5).with_value(3));
    page.add(EventLog::new(Rect::new(52, 10, w - 1, 11)));

    // ---- Вкладка 3: «Навигация» ---------------------------------------
    let p = tabs.add_tab("~Н~авигация");
    let page = tabs.page_mut(p);
    page.add(StaticText::new(Rect::new(1, 0, w - 1, 1), "Путь (щелчок по сегменту или ← → и Enter):"));
    page.add(Breadcrumbs::from_path(Rect::new(1, 1, w - 1, 2), "C:/Users/Гость/Документы/Отчёты/2026"));
    page.add(StaticText::new(Rect::new(1, 3, w - 1, 4), "Уведомления — в правом нижнем углу, исчезают сами (или щелчком):"));
    let mut toast_buttons = [0; 4];
    for (i, title) in ["~С~ведения", "~У~спех", "~В~нимание", "~О~шибка"].iter().enumerate() {
        let x = 1 + i as i32 * 15;
        toast_buttons[i] = page.add(Button::new(Rect::new(x, 5, x + 14, 7), title, CM_TOAST + i as u16, bf::NORMAL));
    }
    page.add(StaticText::new(
        Rect::new(1, 8, w - 1, 10),
        "Задержите мышь над кнопкой — появится подсказка. Над графиком на вкладке «Графики» подсказка своя для каждого столбика.",
    ));
    page.add(EventLog::new(Rect::new(1, 14, w - 1, 15)));

    // ---- Вкладка 4: «Байты и текст» -----------------------------------
    let p = tabs.add_tab("~Б~айты и текст");
    let page = tabs.page_mut(p);
    // Шестнадцатеричный просмотр: байты строки UTF-8 — видно, что русская
    // буква занимает два байта. `editable()` разрешает правку.
    let hsb = page.add(ScrollBar::new(Rect::new(w - 2, 0, w - 1, 3)));
    let hex = page
        .add(HexView::new(Rect::new(1, 0, w - 2, 3), "Привет, Turbo Vision! Hello, world!\n\0\x01\x7f".as_bytes().to_vec(), Some(hsb)).editable());
    page.add(Button::new(Rect::new(1, 3, 16, 5), "~П~рочитать", CM_HEX_DATA, bf::NORMAL));
    let hex_status = page.add(StaticText::new(Rect::new(18, 3, w - 1, 5), "Правьте байты; затем нажмите «Прочитать»."));
    // Сравнение текстов: слева старый, справа новый.
    let dsb = page.add(ScrollBar::new(Rect::new(w - 2, 6, w - 1, 15)));
    let diff = page.add(DiffView::new(Rect::new(1, 6, w - 2, 15), OLD_TEXT, NEW_TEXT, None, Some(dsb)));

    // ---- Вкладка 5: «Диалоги» -------------------------------------------
    let p = tabs.add_tab("~Д~иалоги");
    let page = tabs.page_mut(p);
    page.add(Toolbar::new(Rect::new(1, 0, w - 1, 1)).with_items(vec![
        ToolbarItem::new("~М~астер", CM_WIZARD_DEMO),
        ToolbarItem::separator(),
        ToolbarItem::new("~М~онохром", CM_MONO_DEMO),
    ]));
    page.add(StaticText::new(Rect::new(1, 1, w - 1, 2), "Сетка свойств (F2 — правка, пробел — логическое свойство):"));
    let mut props = PropertyGrid::new(Rect::new(1, 2, w - 1, 12));
    props.set_properties(vec![
        Property::text("title", "Галерея виджетов"),
        Property::boolean("visible", true),
        Property::enum_choice("theme", &["Classic", "Modern"], 0),
        Property::read_only("version", "0.5.0"),
    ]);
    page.add(props);
    page.add(EventLog::new(Rect::new(1, 14, w - 1, 15)));

    d.add(tabs);
    d.add(Button::new(Rect::new(64, 18, 75, 20), "~З~акрыть", cm::CLOSE, bf::NORMAL));
    let ids = Ids { window: d.id(), password, meter, spinner, toast_buttons, city, slider, hex, hex_status, diff };
    (d, ids)
}

/// Вставить галерею в программу: окно, таймер графика и подсказки.
fn open_gallery(app: &mut Program) -> Ids {
    let (d, ids) = gallery();
    app.insert_window(d);
    // Таймер можно запустить и «снаружи» — из программы, зная id
    // представления. `cm::TIMER` будет приходить ему, пока его не
    // остановят (`ctx.stop_timer`) или пока окно не закроют.
    app.ctx.start_repeating_timer(ids.meter, Duration::from_millis(300));
    // Подсказки: текст для любого представления по id.
    let tips = ["Просто к сведению: синее", "Всё получилось: зелёное", "Предупреждение: жёлтое", "Ошибка: красное, держится дольше"];
    for (id, t) in ids.toast_buttons.iter().zip(tips) {
        app.set_tooltip(*id, t);
    }
    app.set_tooltip(ids.city, "Начните вводить: «мо», «са», «ка». → или End — принять, ↑ ↓ — другой вариант");
    app.set_tooltip(ids.slider, "← → — на 1, PgUp / PgDn — на 10, можно тащить мышью");
    app.set_tooltip(ids.hex, "Цифры 0-9 A-F меняют байт; щелчок по правой колонке — правка текстом");
    app.set_tooltip(ids.diff, "F8 / Shift+F8 — к следующему / предыдущему изменению");
    ids
}

// ======================================================================
// Приложение
// ======================================================================

struct App {
    ids: Ids,
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        let Some(c) = ev.command() else { return };
        match c {
            CM_GALLERY => {
                // Галерея уже открыта — просто переходим к ней.
                if app.group.view(self.ids.window).is_some() {
                    app.focus(self.ids.window);
                } else {
                    self.ids = open_gallery(app);
                }
            }
            CM_REVEAL => {
                // `find_mut` находит строку где угодно в дереве — и на странице вкладок.
                if let Some(il) = app.find_mut::<InputLine>(self.ids.password) {
                    il.reveal = !il.reveal;
                }
            }
            CM_SPIN => {
                if let Some(s) = app.find_mut::<Spinner>(self.ids.spinner) {
                    if s.is_running() {
                        s.finish(true, "Синхронизировано");
                    } else {
                        s.start("Синхронизация…");
                    }
                }
            }
            CM_HEX_DATA => {
                if let Some(hex) = app.find::<HexView>(self.ids.hex) {
                    // Данные могут быть невалидным UTF-8: читаем именно байты.
                    let bytes: Vec<_> = hex.data().iter().take(8).map(|b| format!("{b:02X}")).collect();
                    let positions: Vec<_> = hex.modified().collect();
                    let text = format!("Байты: {}\nПравки: {}; позиции: {positions:?}", bytes.join(" "), hex.is_modified());
                    if let Some(status) = app.find_mut::<StaticText>(self.ids.hex_status) {
                        status.text = text;
                    }
                }
            }
            CM_WIZARD_DEMO => {
                let mut w = WizardDialog::new("Демо мастера", 48, 14);
                let p0 = w.add_step("~1~. Приветствие");
                w.page_mut(p0).add(StaticText::new(Rect::new(1, 1, 40, 3), "Три шага — стрелки «Назад» / «Далее»."));
                let p1 = w.add_step("~2~. Настройка");
                w.page_mut(p1).add(StaticText::new(Rect::new(1, 1, 40, 3), "На последнем шаге кнопка «Готово»."));
                let p2 = w.add_step("~3~. Готово");
                w.page_mut(p2).add(StaticText::new(Rect::new(1, 1, 40, 3), "Нажмите «Готово», чтобы закрыть мастер."));
                let (cmd, _) = app.exec_dialog(w);
                if cmd == cm::OK {
                    app.notify(ToastLevel::Success, "Мастер", "Все шаги пройдены.");
                }
            }
            CM_MONO_DEMO => {
                let (cmd, d) = app.exec_dialog(MonoColorDialog::new(0x70));
                if cmd == cm::OK {
                    let msg = format!("Выбран атрибут 0x{:02X}", d.attr());
                    app.notify(ToastLevel::Info, "Монохром", &msg);
                }
            }
            c if (CM_TOAST..CM_TOAST + 4).contains(&c) => {
                let (level, title, text) = match c - CM_TOAST {
                    0 => (ToastLevel::Info, "Сведения", "Новых писем нет."),
                    1 => (ToastLevel::Success, "Сохранено", "Файл «отчёт.txt» записан на диск."),
                    2 => (ToastLevel::Warning, "Внимание", "На диске осталось меньше 1 ГБ."),
                    _ => (ToastLevel::Error, "Ошибка", "Сервер не отвечает. Повторите попытку позже."),
                };
                if level == ToastLevel::Error {
                    // Ошибку покажем подольше: своё время показа — через `show_toast`.
                    app.show_toast(Toast::new(level, title, text).with_duration(Duration::from_secs(8)));
                } else {
                    app.notify(level, title, text);
                }
            }
            _ => return,
        }
        ev.clear();
    }
}

fn main() -> std::io::Result<()> {
    // Встроенные надписи библиотеки и названия месяцев — по-русски.
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~Ф~айл",
        Menu::new().item_key("~Г~алерея", CM_GALLERY, kb::f(2), "F2").separator().item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Галерея", kb::f(2), CM_GALLERY),
        StatusItem::new("~Ctrl+P~ Команды", kb::ctrl('P'), cm::COMMAND_PALETTE),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
        StatusItem::new("", kb::F10, cm::MENU),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    let ids = open_gallery(&mut app);
    app.notify(ToastLevel::Info, "Галерея", "Ctrl+PgDn — следующая вкладка. Задержите мышь над кнопкой — подсказка.");
    app.run(&mut App { ids });
    Ok(())
}

// ======================================================================
// Проверка на «невидимом» терминале: `cargo test --example gallery`
// ======================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    fn open() -> (Program, App) {
        locale::set_language(locale::Language::Ru);
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let ids = open_gallery(&mut app);
        (app, App { ids })
    }

    fn press(app: &mut Program, h: &mut App, k: Key, m: Mods) {
        app.handle(Event::KeyDown(KeyEvent::new(k, m)), Some(h));
    }

    #[test]
    fn pages_draw() {
        let (mut app, mut h) = open();
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Галерея виджетов") && s.contains("Город:") && s.contains("50%"), "{s}");
        assert!(s.contains("Пн Вт Ср Чт Пт Сб Вс"), "календарь: {s}");
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Москва") && s.contains("12.5") && s.contains("Синхронизация"), "{s}");
        assert!(s.contains("Оценка") && s.contains('★'), "оценка должна быть видна: {s}");
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("D0 9F D1 80"), "байты «Пр» в UTF-8: {s}");
        assert!(s.contains("Turbo Vision"), "{s}");
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Свойство") || s.contains("Property"), "property grid: {s}");
        assert!(s.contains("Мастер"), "{s}");
    }

    #[test]
    fn timer_feeds_chart() {
        let (mut app, mut h) = open();
        app.pump(&mut h);
        let n0 = app.find::<LoadMeter>(h.ids.meter).unwrap().spark.values().len();
        for _ in 0..3 {
            app.advance_timers(Duration::from_millis(300));
            app.pump(&mut h);
        }
        let n = app.find::<LoadMeter>(h.ids.meter).unwrap().spark.values().len();
        assert_eq!(n, n0 + 3);
    }

    #[test]
    fn commands_toasts_and_reveal() {
        let (mut app, mut h) = open();
        app.handle(Event::command_event(CM_TOAST + 1), Some(&mut h));
        app.handle(Event::command_event(CM_TOAST + 3), Some(&mut h));
        assert_eq!(app.toasts().len(), 2);
        assert_eq!(app.toasts()[1].level, ToastLevel::Error);
        app.handle(Event::command_event(CM_REVEAL), Some(&mut h));
        assert!(app.find::<InputLine>(h.ids.password).unwrap().reveal);
        app.handle(Event::command_event(CM_SPIN), Some(&mut h));
        assert_eq!(app.find::<Spinner>(h.ids.spinner).unwrap().state(), SpinnerState::Done);
    }

    #[test]
    fn slider_reports_to_event_log() {
        let (mut app, mut h) = open();
        app.focus(h.ids.slider);
        press(&mut app, &mut h, Key::Right, Mods::NONE);
        press(&mut app, &mut h, Key::PgUp, Mods::NONE);
        app.redraw();
        assert!(app.screen_text().contains("Событие: громкость 61%"), "{}", app.screen_text());
        // Автодополнение: «ка» → бледное «зань», → принимает.
        app.focus(h.ids.city);
        for c in "ка".chars() {
            press(&mut app, &mut h, Key::Char(c), Mods::NONE);
        }
        press(&mut app, &mut h, Key::Right, Mods::NONE);
        assert_eq!(app.find::<InputLine>(h.ids.city).unwrap().text(), "Казань");
    }

    #[test]
    fn rating_reports_value_and_hex_returns_edited_bytes() {
        let (mut app, mut h) = open();
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        let mut rating = None;
        app.group.for_each_view(&mut |v| {
            if v.as_any().is::<Rating>() {
                rating = Some(v.vs().id);
            }
        });
        let rating = rating.unwrap();
        app.focus(rating);
        press(&mut app, &mut h, Key::Right, Mods::NONE);
        app.pump(&mut h);
        assert_eq!(app.find::<Rating>(rating).unwrap().value(), 4);
        app.redraw();
        assert!(app.screen_text().contains("Событие: оценка 4"));

        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        press(&mut app, &mut h, Key::PgDn, Mods::CTRL);
        app.focus(h.ids.hex);
        for c in ['4', '1'] {
            press(&mut app, &mut h, Key::Char(c), Mods::NONE);
        }
        app.handle(Event::command_event(CM_HEX_DATA), Some(&mut h));
        let hex = app.find::<HexView>(h.ids.hex).unwrap();
        assert_eq!(hex.data()[0], b'A');
        assert_eq!(hex.modified().collect::<Vec<_>>(), vec![0]);
        let status = &app.find::<StaticText>(h.ids.hex_status).unwrap().text;
        assert!(status.starts_with("Байты: 41"), "{status}");
        assert!(status.contains("Правки: true; позиции: [0]"), "{status}");
    }
}
