//! Разделители (`Splitter`): окно из трёх частей, границы между которыми
//! двигаются мышью и клавишами.
//!
//! Запуск: `cargo run --example splitter`
//!
//! ```text
//! ╔═[■]══════════════════╤═ Обозреватель: 24 | 15 ═════════════════[↑]═╗
//! ║ Вкладки             ▲│ Разделитель — это линия, которая знает своих  ║
//! ║ Разделители         ■│ соседей. Потяните её мышью: левая часть       ║
//! ║ Палитра команд      ▒│ станет шире, правая — уже, а текст справа     ║
//! ║ …                   ▼│ сам перенесётся по новой ширине.              ║
//! ╟──────────────────────┴───────────────────────────────────────────────╢
//! ║ Вертикальный разделитель: x = 24                                     ║   ← журнал
//! ║ Горизонтальный разделитель: y = 15                                   ║
//! ╚══════════════════════════════════════════════════════════════════════╝
//! ```
//!
//! Что показывает пример:
//!
//! * вертикальный разделитель между списком и текстом справа; полоса
//!   прокрутки списка «прилипла» к разделителю (`moving`) и едет вместе
//!   с ним;
//! * горизонтальный разделитель между верхней частью и журналом снизу;
//!   он двигает **все** представления верхней части, в том числе
//!   вертикальный разделитель, — поэтому линии всегда сходятся в `┴`;
//! * наименьшие размеры частей (`min_sizes`);
//! * клавиши: Ctrl+← / Ctrl+→ двигают вертикальный разделитель,
//!   Ctrl+↑ / Ctrl+↓ — горизонтальный;
//! * двойной щелчок по разделителю возвращает его на исходное место;
//! * окно можно растянуть (Ctrl+F5 или мышью за правый нижний угол):
//!   растёт верхняя часть, журнал остаётся той же высоты;
//! * как узнать о сдвиге: окно сверяет положение разделителей после
//!   каждого события и пишет его в заголовок и журнал.
//!
//! Alt+X — выход.

use tvision::*;

// ======================================================================
// Данные
// ======================================================================

/// Пункты списка слева.
const TOPICS: &[&str] = &[
    "Вкладки",
    "Разделители",
    "Палитра команд",
    "Окна и диалоги",
    "Меню",
    "Строка состояния",
    "Списки и таблицы",
    "Дерево",
    "Редактор",
    "Файловые панели",
    "Раскладки",
    "Темы",
    "Настройки",
];

/// Текст справа. `StaticText` переносит его по словам по своей ширине —
/// при сдвиге вертикального разделителя хорошо видно, как текст
/// перестраивается.
const ABOUT: &str = "Разделитель — это линия, которая знает своих соседей. \
Потяните её мышью: левая часть станет шире, правая — уже, а этот текст \
сам перенесётся по новой ширине.\n\n\
Соседей у разделителя может быть несколько с каждой стороны. Слева от \
вертикального — список и его полоса прокрутки, справа — этот текст. Над \
горизонтальным — вся верхняя часть, включая вертикальный разделитель, \
под ним — журнал.\n\n\
Части не становятся меньше заданного размера: попробуйте утащить \
разделитель до самого края.\n\n\
Двойной щелчок по разделителю возвращает его на исходное место.";

// ======================================================================
// Окно
// ======================================================================

/// Окно-обёртка вокруг обычного [`Window`]: так поступают, когда окну
/// нужно своё поведение (здесь — следить за разделителями). Всё
/// остальное — рамку, детей, перетаскивание — делает `Window`.
struct Explorer {
    win: Window,
    /// Id разделителей.
    vsplit: ViewId,
    hsplit: ViewId,
    /// Журнал внизу.
    log: ViewId,
    /// Положения разделителей, которые мы уже показали.
    shown: (i32, i32),
}

impl Explorer {
    fn new(bounds: Rect) -> Self {
        let mut win = Window::new(bounds, "Обозреватель", 1);
        let (w, h) = (bounds.width(), bounds.height());
        // Строка горизонтального разделителя: журнал внизу — 6 строк.
        let hs = h - 8;
        // Столбец вертикального разделителя.
        let vs = 24;

        // ---- Верхняя часть -------------------------------------------
        // Режимы изменения размера (`gf::*`) решают, что происходит при
        // растягивании окна. Верхняя часть тянется вниз (GROW_HI_Y),
        // текст справа — ещё и вправо (GROW_HI_X).
        let mut sb = ScrollBar::new(Rect::new(vs - 1, 1, vs, hs));
        sb.vs.grow_mode = gf::GROW_HI_Y;
        let sb = win.add(sb);
        let mut list = ListBox::new(Rect::new(1, 1, vs - 1, hs), 1, Some(sb));
        list.set_items(TOPICS.iter().map(|s| s.to_string()).collect());
        list.vs.grow_mode = gf::GROW_HI_Y;
        let list = win.add(list);

        let mut about = StaticText::new(Rect::new(vs + 2, 1, w - 2, hs), ABOUT);
        about.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let about = win.add(about);

        // ---- Нижняя часть: журнал ------------------------------------
        // Журнал «едет» вниз вместе с нижним краем окна (GROW_LO_Y и
        // GROW_HI_Y) и тянется по ширине — высота его не меняется.
        let mut log = Terminal::new(Rect::new(1, hs + 1, w - 1, h - 1), None, None, 200);
        log.vs.grow_mode = gf::GROW_HI_X | gf::GROW_LO_Y | gf::GROW_HI_Y;
        let log = win.add(log);

        // ---- Вертикальный разделитель --------------------------------
        // Стоит в столбце `vs` от строки 1 до строки горизонтального
        // разделителя. Верхний конец касается рамки — получится `╤`,
        // нижний — горизонтального разделителя, получится `┴`. Для этого
        // ничего делать не нужно: линии соединяются сами.
        let vsplit = win.add(
            Splitter::vertical(Rect::new(vs, 1, vs + 1, hs))
                // Слева — список, справа — текст. Полоса прокрутки списка
                // стоит вплотную к разделителю: она не должна ни сужаться,
                // ни расширяться — только ехать вместе с ним.
                .between(&[list], &[about])
                .moving(&[sb])
                // Список — не уже 10 клеток, текст — не уже 16.
                .min_sizes(10, 16)
                .keys(KeyEvent::new(Key::Left, Mods::CTRL), KeyEvent::new(Key::Right, Mods::CTRL)),
        );

        // ---- Горизонтальный разделитель ------------------------------
        // Над ним — вся верхняя часть, и вертикальный разделитель тоже:
        // иначе после сдвига вниз он не доставал бы до горизонтального.
        let hsplit = win.add(
            Splitter::horizontal(Rect::new(1, hs, w - 1, hs + 1))
                .between(&[list, sb, about, vsplit], &[log])
                .min_sizes(3, 2)
                .keys(KeyEvent::new(Key::Up, Mods::CTRL), KeyEvent::new(Key::Down, Mods::CTRL))
                // Едет вниз вместе с нижним краем окна (как журнал).
                .grow(gf::GROW_HI_X | gf::GROW_LO_Y | gf::GROW_HI_Y),
        );

        // Фокус — в список (иначе он достался бы последнему выбираемому).
        win.select(list);
        let mut e = Explorer { win, vsplit, hsplit, log, shown: (0, 0) };
        e.report();
        e
    }

    /// Текущие положения разделителей: (x вертикального, y горизонтального).
    fn positions(&self) -> (i32, i32) {
        let pos = |id| self.win.group.find::<Splitter>(id).map(|s| s.position()).unwrap_or(0);
        (pos(self.vsplit), pos(self.hsplit))
    }

    /// Если разделители сдвинулись — обновить заголовок и записать в журнал.
    ///
    /// Разделитель сообщает о сдвиге сообщением `cm::SPLITTER_MOVED`, но
    /// его получают **соседи** разделителя (дети окна), а не само окно.
    /// Окну проще сверять положения после каждого события — это дёшево.
    fn report(&mut self) {
        let now = self.positions();
        if now == self.shown {
            return;
        }
        let was = self.shown;
        self.shown = now;
        self.win.title = format!("Обозреватель: {} | {}", now.0, now.1);
        if let Some(log) = self.win.group.find_mut::<Terminal>(self.log) {
            if was.0 != now.0 {
                log.write_line(&format!("Вертикальный разделитель: x = {}", now.0));
            }
            if was.1 != now.1 {
                log.write_line(&format!("Горизонтальный разделитель: y = {}", now.1));
            }
        }
    }
}

impl View for Explorer {
    // Обязательные методы и методы группы — делегируем группе окна.
    tvision::impl_group_basics!(win.group);

    fn as_window(&self) -> Option<&Window> {
        Some(&self.win)
    }

    fn as_window_mut(&mut self) -> Option<&mut Window> {
        Some(&mut self.win)
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.win.draw_window(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.win.palette
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        self.win.set_window_state(flag, enable);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        // Всё делает окно (и разделители внутри него)…
        self.win.handle_window_event(ev, ctx);
        // …а мы только смотрим, не сдвинулось ли что-нибудь.
        self.report();
    }
}

// ======================================================================
// Приложение
// ======================================================================

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~О~кно",
        Menu::new()
            .item_key("Р~а~спахнуть", cm::ZOOM, kb::F5, "F5")
            .item_key("~Р~азмер/перемещение", cm::RESIZE, kb::CTRL_F5, "Ctrl+F5")
            .separator()
            .item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
        StatusItem::new("~Ctrl+←→↑↓~ Разделители", kb::F10, cm::MENU),
        StatusItem::new("", kb::F5, cm::ZOOM),
        StatusItem::new("", kb::CTRL_F5, cm::RESIZE),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    // Окно — на весь рабочий стол.
    let size = app.desktop().vs().size;
    app.insert_window(Explorer::new(Rect::new(0, 0, size.x, size.y)));
    app.run(&mut program::NoHandler);
    Ok(())
}

// ======================================================================
// Проверка на «невидимом» терминале: `cargo test --example splitter`
// ======================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::event::MB_LEFT;
    use tvision::platform::HeadlessBackend;

    /// Программа 80 × 24 без меню: окно 80 × 24 в точке (0, 0), поэтому
    /// координаты окна совпадают с экранными.
    fn open() -> (Program, ViewId) {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 24)), None, None);
        let id = app.insert_window(Explorer::new(Rect::new(0, 0, 80, 24)));
        app.redraw();
        (app, id)
    }

    fn mouse(app: &mut Program, ev: fn(MouseEvent) -> Event, x: i32, y: i32) {
        app.handle(ev(MouseEvent { pos: Point::new(x, y), buttons: MB_LEFT, ..Default::default() }), None);
    }

    fn positions(app: &Program, id: ViewId) -> (i32, i32) {
        app.find::<Explorer>(id).unwrap().positions()
    }

    #[test]
    fn lines_join_and_title_shows_positions() {
        let (app, _) = open();
        let s = app.screen_text();
        println!("{s}");
        let lines: Vec<&str> = s.lines().collect();
        // `╤` — вертикальный упирается в рамку, `┴` — в горизонтальный,
        // `╟ … ╢` — горизонтальный упирается в рамку.
        assert_eq!(lines[0].chars().nth(24), Some('╤'), "{s}");
        assert_eq!(lines[16].chars().nth(24), Some('┴'), "{s}");
        assert!(lines[16].starts_with('╟') && lines[16].ends_with('╢'), "{s}");
        assert!(s.contains("Обозреватель: 24 | 16"), "{s}");
    }

    #[test]
    fn drag_vertical_then_horizontal_with_keys() {
        let (mut app, id) = open();
        // Мышью: вертикальный из x = 24 в x = 40.
        mouse(&mut app, Event::MouseDown, 24, 5);
        mouse(&mut app, Event::MouseMove, 40, 5);
        mouse(&mut app, Event::MouseUp, 40, 5);
        assert_eq!(positions(&app, id).0, 40);
        // Клавишами: горизонтальный на две строки вверх.
        for _ in 0..2 {
            app.handle(Event::KeyDown(KeyEvent::new(Key::Up, Mods::CTRL)), None);
        }
        assert_eq!(positions(&app, id).1, 14);
        // Вертикальный разделитель укоротился вместе с верхней частью, и
        // линии по-прежнему сходятся.
        app.redraw();
        let s = app.screen_text();
        assert_eq!(s.lines().nth(14).unwrap().chars().nth(40), Some('┴'), "{s}");
        // Журнал записал оба сдвига (последний — горизонтальный).
        assert!(s.contains("Вертикальный разделитель: x = 40") && s.contains("Горизонтальный разделитель: y = 14"), "{s}");
    }

    #[test]
    fn min_sizes_hold() {
        let (mut app, id) = open();
        // Тащим вертикальный к самому левому краю: список — не уже 10.
        mouse(&mut app, Event::MouseDown, 24, 5);
        mouse(&mut app, Event::MouseMove, 0, 5);
        mouse(&mut app, Event::MouseUp, 0, 5);
        // Список с x = 1 шириной 10 → полоса прокрутки в x = 11,
        // разделитель в x = 12.
        assert_eq!(positions(&app, id).0, 12);
        // Горизонтальный — к самому низу: журналу остаётся 2 строки
        // (21 и 22; строка 23 — нижняя рамка), разделитель — в y = 20.
        mouse(&mut app, Event::MouseDown, 60, 16);
        mouse(&mut app, Event::MouseMove, 60, 30);
        mouse(&mut app, Event::MouseUp, 60, 30);
        assert_eq!(positions(&app, id).1, 20);
    }
}
