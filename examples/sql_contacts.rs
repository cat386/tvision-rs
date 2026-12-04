//! Контакты: сквозной пример `tvision::sql`.
//!
//! Открыть базу → параметризованный `SELECT` → результат в `Table` →
//! правка ячейки → сохранение по первичному ключу в транзакции.
//!
//! ```text
//! cargo run --features sqlite --example sql_contacts                 # учебная база в памяти
//! cargo run --features sqlite --example sql_contacts -- контакты.db  # свой файл
//! ```
//!
//! Клавиши: строка поиска — начало имени, Enter — найти; Tab — к таблице;
//! буква или F2 — править ячейку, Enter — принять; Ctrl+S — сохранить
//! правки, F8 — отменить их, F5 — перечитать; Alt+X — выход.

use std::rc::Rc;

use tvision::sql::{Database, ErrorKind, SqlError, SqlTableModel};
use tvision::*;

// Номера меньше 256: такие команды можно выключать (Ctrl+S без правок).
const CM_FIND: u16 = 200;
const CM_SAVE: u16 = 201;
const CM_REVERT: u16 = 202;
const CM_RELOAD: u16 = 203;

/// Учебная база: несколько контактов.
pub fn demo_db(url: &str) -> Result<Database, SqlError> {
    let db = Database::open(url)?;
    db.exec(
        "CREATE TABLE IF NOT EXISTS contacts (
            id    INTEGER PRIMARY KEY,
            name  TEXT NOT NULL,
            phone TEXT UNIQUE,
            email TEXT)",
        &[],
    )?;
    let n: i64 = db.query("SELECT count(*) FROM contacts").fetch_one()?.get(0usize)?;
    if n == 0 {
        let tx = db.transaction()?;
        for (name, phone, email) in [
            ("Анна Иванова", "111-11-11", Some("anna@example.org")),
            ("Антон Петров", "222-22-22", None),
            ("Борис Сидоров", "333-33-33", Some("boris@example.org")),
            ("Вера Кузнецова", "444-44-44", None),
        ] {
            db.exec("INSERT INTO contacts (name, phone, email) VALUES (?, ?, ?)", &[&name, &phone, &email])?;
        }
        tx.commit()?;
    }
    Ok(db)
}

/// Понятный текст ошибки сохранения.
pub fn save_error_text(e: &SqlError) -> String {
    match e.kind {
        ErrorKind::Constraint => format!("Такой телефон уже есть или имя пустое.\nИзменения не сохранены.\n({})", e.message),
        ErrorKind::Conflict => "Запись удалена другой программой.\nF5 — перечитать список.".into(),
        ErrorKind::Busy => "База занята другой программой.\nПовторите позже.".into(),
        _ => e.to_string(),
    }
}

// ----------------------------------------------------------------------
// Окно: поиск, состояние, таблица
// ----------------------------------------------------------------------

pub struct ContactsWindow {
    win: Window,
    search: ViewId,
    status: ViewId,
    table: ViewId,
    pub model: SqlTableModel,
    /// `revision` модели, уже показанная таблицей.
    seen: u64,
}

impl ContactsWindow {
    pub fn new(bounds: Rect, model: SqlTableModel) -> Self {
        let mut win = Window::new(bounds, "Контакты", 1);
        let i = win.interior();
        let mut line = InputLine::new(Rect::new(i.a.x + 7, i.a.y, i.a.x + 37, i.a.y + 1), 60);
        line.vs.grow_mode = 0;
        let search = win.add(line);
        win.add(Label::new(Rect::new(i.a.x, i.a.y, i.a.x + 7, i.a.y + 1), "~П~оиск", Some(search)));
        let mut st = StaticText::new(Rect::new(i.a.x + 38, i.a.y, i.b.x, i.a.y + 1), "");
        st.vs.grow_mode = gf::GROW_HI_X;
        let status = win.add(st);
        let v = win.standard_scroll_bar(true);
        let h = win.standard_scroll_bar(false);
        let mut t = Table::new(Rect::new(i.a.x, i.a.y + 1, i.b.x, i.b.y), Box::new(model.clone()), Some(v), Some(h))
            .selection(SelectionMode::Cell)
            .editable(true)
            .grid(true);
        t.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        t.set_columns(vec![TableColumn::new(4).align(Align::Right), TableColumn::new(22), TableColumn::new(12), TableColumn::new(24)]);
        let table = win.add(t);
        win.select(search);
        ContactsWindow { win, search, status, table, model, seen: u64::MAX }
    }

    pub fn search_text(&self) -> String {
        self.win.group.find::<InputLine>(self.search).map(|l| l.text()).unwrap_or_default()
    }

    pub fn table(&self) -> &Table {
        self.win.group.find::<Table>(self.table).unwrap()
    }

    pub fn status_text(&self) -> String {
        self.win.group.find::<StaticText>(self.status).map(|s| s.text.clone()).unwrap_or_default()
    }

    pub fn set_status(&mut self, s: &str) {
        let id = self.status;
        if let Some(t) = self.win.group.find_mut::<StaticText>(id) {
            t.text = s.to_string();
        }
    }

    /// Модель изменилась — обновить таблицу и строку состояния. Вызывается
    /// из `AppHandler::idle`: `Table` сама об изменениях модели не узнаёт.
    pub fn sync(&mut self) {
        let rev = self.model.revision();
        if rev == self.seen {
            return;
        }
        self.seen = rev;
        let id = self.table;
        if let Some(t) = self.win.group.find_mut::<Table>(id) {
            t.refresh();
        }
        if let Some(e) = self.model.last_error() {
            self.set_status(&format!("■ {}", e.message));
        } else if self.model.is_dirty_any() {
            self.set_status(&format!("Не сохранено строк: {} (Ctrl+S / F8)", self.model.dirty_rows()));
        }
    }
}

impl View for ContactsWindow {
    tvision::impl_group_basics!(win.group);

    fn as_window(&self) -> Option<&Window> {
        Some(&self.win)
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
        let in_search = self.win.group.current_view().map(|v| v.vs().id) == Some(self.search);
        if in_search && matches!(ev, Event::KeyDown(k) if k.key == Key::Enter && k.mods == Mods::NONE) {
            ctx.post_command(CM_FIND, Info::None);
            ev.clear();
            return;
        }
        self.win.handle_window_event(ev, ctx);
    }
}

// ----------------------------------------------------------------------
// Приложение
// ----------------------------------------------------------------------

pub struct App {
    pub db: Rc<Database>,
    pub window: ViewId,
}

impl App {
    fn win<'a>(&self, app: &'a mut Program) -> &'a mut ContactsWindow {
        app.find_mut::<ContactsWindow>(self.window).expect("окно контактов")
    }

    /// Параметризованный SELECT: имя начинается с введённого.
    pub fn find(&mut self, app: &mut Program) {
        let w = self.win(app);
        let prefix = w.search_text();
        if w.model.is_dirty_any() {
            return w.set_status("Сначала сохраните (Ctrl+S) или отмените (F8) правки.");
        }
        w.model.set_filter("name LIKE :p || '%'").bind_named("p", prefix.trim());
        match w.model.select() {
            Ok(0) => w.set_status(&format!("Ничего не найдено по «{}».", prefix.trim())),
            Ok(n) => w.set_status(&format!("Найдено: {n}.")),
            Err(e) => w.set_status(&format!("■ {}", e.message)),
        }
        w.sync();
    }

    /// Ctrl+S: правки — одной транзакцией по первичному ключу.
    pub fn save(&mut self, app: &mut Program) {
        let model = self.win(app).model.clone();
        match model.submit_all() {
            Ok(0) => self.win(app).set_status("Нечего сохранять."),
            Ok(n) => self.win(app).set_status(&format!("Сохранено строк: {n}.")),
            Err(e) => {
                self.win(app).sync();
                message_box(app, &save_error_text(&e), mf::ERROR | mf::OK_BUTTON);
            }
        }
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        match ev.command() {
            Some(CM_FIND) | Some(CM_RELOAD) => self.find(app),
            Some(CM_SAVE) => self.save(app),
            Some(CM_REVERT) => {
                let w = self.win(app);
                w.model.revert_all();
                w.set_status("Правки отменены.");
            }
            _ => return,
        }
        ev.clear();
    }

    fn idle(&mut self, app: &mut Program) {
        let Some(w) = app.find_mut::<ContactsWindow>(self.window) else { return };
        w.sync();
        let dirty = w.model.is_dirty_any();
        app.ctx.set_command(CM_SAVE, dirty);
        app.ctx.set_command(CM_REVERT, dirty);
    }
}

pub fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![
        StatusItem::new("~Ctrl+S~ Сохранить", kb::ctrl('s'), CM_SAVE),
        StatusItem::new("~F8~ Отменить правки", kb::f(8), CM_REVERT),
        StatusItem::new("~F5~ Перечитать", kb::f(5), CM_RELOAD),
        StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT),
    ])]
}

pub fn start(app: &mut Program, db: Database) -> Result<App, SqlError> {
    let db = Rc::new(db);
    let model = SqlTableModel::new(db.clone(), "contacts")?;
    for (i, h) in ["№", "Имя", "Телефон", "Почта"].iter().enumerate() {
        model.set_header(i, h);
    }
    let r = app.desktop().group.vs.extent();
    let window = app.insert_window(ContactsWindow::new(r, model));
    let mut h = App { db, window };
    h.find(app);
    Ok(h)
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let url = std::env::args().nth(1).map(|p| format!("sqlite:{p}")).unwrap_or_else(|| "sqlite::memory:".into());
    let db = demo_db(&url).unwrap_or_else(|e| {
        eprintln!("{url}: {e}");
        std::process::exit(1)
    });
    let mut app = Program::with_terminal(None, Some(status()))?;
    let mut h = start(&mut app, db).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    app.run(&mut h);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    fn program() -> (Program, App) {
        let b = HeadlessBackend::new(100, 20);
        let mut app = Program::new(Box::new(b), None, Some(status()));
        let mut h = start(&mut app, demo_db("sqlite::memory:").unwrap()).unwrap();
        app.pump(&mut h);
        app.redraw();
        (app, h)
    }

    fn keys(app: &mut Program, h: &mut App, ks: &[KeyEvent]) {
        for k in ks {
            app.put_event(Event::KeyDown(*k));
        }
        app.pump(h);
        app.pump(h);
        app.redraw();
    }

    fn typed(s: &str) -> Vec<KeyEvent> {
        s.chars().map(|c| KeyEvent::new(Key::Char(c), Mods::NONE)).collect()
    }

    fn win<'a>(app: &'a Program, h: &App) -> &'a ContactsWindow {
        app.find::<ContactsWindow>(h.window).unwrap()
    }

    fn phone_in_db(h: &App, name: &str) -> Option<String> {
        h.db.query("SELECT phone FROM contacts WHERE name = ?").bind(name).fetch_one().unwrap().get(0usize).unwrap()
    }

    /// Найти «Ан», перейти к телефону второй строки, набрать новый номер.
    fn find_and_edit(app: &mut Program, h: &mut App, phone: &str) {
        let mut ks = typed("Ан");
        ks.push(kb::ENTER);
        keys(app, h, &ks);
        assert_eq!(win(app, h).status_text(), "Найдено: 2.");
        // Tab — к таблице; ↓ — вторая строка; → → — столбец «Телефон».
        let mut ks =
            vec![kb::TAB, KeyEvent::new(Key::Down, Mods::NONE), KeyEvent::new(Key::Right, Mods::NONE), KeyEvent::new(Key::Right, Mods::NONE)];
        ks.extend(typed(phone));
        ks.push(kb::ENTER);
        keys(app, h, &ks);
    }

    #[test]
    fn first_screen_shows_all_contacts() {
        let (app, h) = program();
        let s = app.screen_text();
        assert!(s.contains("Найдено: 4.") && s.contains("Телефон") && s.contains("Вера Кузнецова"), "{s}");
        assert_eq!(win(&app, &h).table().model().cell(1, 3), "·", "NULL в почте");
    }

    #[test]
    fn edit_and_save_in_transaction() {
        let (mut app, mut h) = program();
        find_and_edit(&mut app, &mut h, "999-99-99");
        assert_eq!(win(&app, &h).table().model().cell(1, 2), "999-99-99");
        assert!(app.screen_text().contains("Не сохранено строк: 1"), "{}", app.screen_text());
        assert_eq!(phone_in_db(&h, "Антон Петров").as_deref(), Some("222-22-22"), "до Ctrl+S база прежняя");
        keys(&mut app, &mut h, &[kb::ctrl('s')]);
        assert_eq!(win(&app, &h).status_text(), "Сохранено строк: 1.");
        assert_eq!(phone_in_db(&h, "Антон Петров").as_deref(), Some("999-99-99"));
    }

    #[test]
    fn empty_result_shows_headers_only() {
        let (mut app, mut h) = program();
        let mut ks = typed("Я");
        ks.push(kb::ENTER);
        keys(&mut app, &mut h, &ks);
        let w = win(&app, &h);
        assert_eq!(w.status_text(), "Ничего не найдено по «Я».");
        assert_eq!(w.table().model().row_count(), 0);
        assert!(app.screen_text().contains("Телефон"), "заголовки на месте");
        // Сохранять нечего: Ctrl+S выключена.
        keys(&mut app, &mut h, &[kb::ctrl('s')]);
        assert_eq!(win(&app, &h).status_text(), "Ничего не найдено по «Я».");
    }

    #[test]
    fn save_error_rolls_back_and_keeps_edit() {
        let (mut app, mut h) = program();
        // Телефон Анны — дубликат: UNIQUE не даст сохранить.
        find_and_edit(&mut app, &mut h, "111-11-11");
        // Сообщение об ошибке модальное: Enter в очереди закроет его.
        app.put_event(Event::KeyDown(kb::ctrl('s')));
        app.put_event(Event::KeyDown(kb::ENTER));
        app.pump(&mut h);
        app.pump(&mut h);
        app.redraw();
        assert_eq!(phone_in_db(&h, "Антон Петров").as_deref(), Some("222-22-22"), "откат");
        let w = win(&app, &h);
        assert!(w.model.is_dirty(1, 2), "правка осталась");
        assert!(w.status_text().starts_with("■ ") && w.status_text().contains("UNIQUE"), "{}", w.status_text());
        assert_eq!(w.model.last_error().unwrap().kind, ErrorKind::Constraint);
        // F8 — отменить правки.
        keys(&mut app, &mut h, &[kb::f(8)]);
        assert_eq!(win(&app, &h).table().model().cell(1, 2), "222-22-22");
        assert!(!win(&app, &h).model.is_dirty_any());
    }

    #[test]
    fn number_column_rejects_text() {
        let (mut app, mut h) = program();
        let db = h.db.clone();
        db.exec("ALTER TABLE contacts ADD COLUMN age INTEGER", &[]).unwrap();
        // Модель с новым столбцом.
        let m = SqlTableModel::new(db, "contacts").unwrap();
        m.select().unwrap();
        let mut t: Box<dyn TableModel> = Box::new(m.clone());
        assert!(!t.set_cell(0, 4, "много"));
        assert!(m.last_error().unwrap().message.contains("целое"));
        keys(&mut app, &mut h, &[]);
    }
}
