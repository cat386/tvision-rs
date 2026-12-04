//! Консоль SQL на tvision-sql: строка запроса сверху, результат — в
//! `Table` через `SqlQueryModel`. Тот же сценарий, что `sqlite_query` в
//! tvision-rs, но через слой баз данных; чтение из файловой базы идёт в
//! фоновом потоке (`QueryJob`), и интерфейс не замирает.
//!
//! ```text
//! cargo run -p tvision-sql --example sql_console                # учебная база в памяти
//! cargo run -p tvision-sql --example sql_console -- мои.db      # свой файл (чтение — в фоне)
//! ```
//!
//! Клавиши: Enter (в строке) или F9 — выполнить, Esc — остановить долгий
//! запрос, F2 — список таблиц, Tab — к таблице, Alt+X — выход.

use std::rc::Rc;

use tvision::*;
use tvision_sql::{Database, QueryJob, SqlError, SqlQueryModel};

const CM_RUN: u16 = 140;
const CM_TABLES: u16 = 141;
const CM_STOP: u16 = 142;
/// Больше строк в таблицу не читаем.
pub const MAX_ROWS: usize = 1000;

/// Учебная база: страны и города.
pub fn demo_db(url: &str) -> Result<Database, SqlError> {
    let db = Database::open(url)?;
    if !db.tables()?.contains(&"cities".to_string()) {
        let tx = db.transaction()?;
        for sql in [
            "CREATE TABLE countries (id INTEGER PRIMARY KEY, name TEXT, capital TEXT)",
            "CREATE TABLE cities (id INTEGER PRIMARY KEY, name TEXT, country_id INTEGER, population INTEGER)",
            "INSERT INTO countries (name, capital) VALUES ('Россия', 'Москва'), ('Франция', 'Париж'), ('Япония', 'Токио')",
            "INSERT INTO cities (name, country_id, population) VALUES
               ('Москва', 1, 13100000), ('Санкт-Петербург', 1, 5600000), ('Казань', 1, 1300000),
               ('Париж', 2, 2100000), ('Лион', 2, 520000), ('Токио', 3, 14000000), ('Осака', 3, 2700000)",
        ] {
            db.exec(sql, &[])?;
        }
        tx.commit()?;
    }
    Ok(db)
}

/// Запрос читает данные (его можно выполнить в фоне).
pub fn is_read(sql: &str) -> bool {
    let w = sql.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    matches!(w.as_str(), "SELECT" | "WITH" | "VALUES" | "PRAGMA" | "EXPLAIN")
}

pub struct ConsoleWindow {
    win: Window,
    input: ViewId,
    table: ViewId,
    seen: u64,
}

impl ConsoleWindow {
    pub fn new(bounds: Rect, model: &SqlQueryModel) -> Self {
        let mut win = Window::new(bounds, "SQL", 1);
        let i = win.interior();
        let mut line = InputLine::new(Rect::new(i.a.x, i.a.y, i.b.x, i.a.y + 1), 1000);
        line.vs.grow_mode = gf::GROW_HI_X;
        line.set_text(
            "SELECT c.name, c.population, k.name AS country FROM cities c JOIN countries k ON k.id = c.country_id ORDER BY population DESC",
        );
        let v = win.standard_scroll_bar(true);
        let h = win.standard_scroll_bar(false);
        let mut t = Table::new(Rect::new(i.a.x, i.a.y + 1, i.b.x, i.b.y), Box::new(model.clone()), Some(v), Some(h))
            .selection(SelectionMode::Cell)
            .striped(true);
        t.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let table = win.add(t);
        let input = win.add(line);
        win.select(input);
        ConsoleWindow { win, input, table, seen: u64::MAX }
    }

    pub fn sql(&self) -> String {
        self.win.group.find::<InputLine>(self.input).map(|l| l.text()).unwrap_or_default()
    }

    pub fn set_sql(&mut self, s: &str) {
        let id = self.input;
        if let Some(l) = self.win.group.find_mut::<InputLine>(id) {
            l.set_text(s);
        }
    }

    pub fn table(&self) -> &Table {
        self.win.group.find::<Table>(self.table).unwrap()
    }

    pub fn title(&self) -> &str {
        &self.win.title
    }

    pub fn set_title(&mut self, s: &str) {
        self.win.title = s.to_string();
    }

    /// Новый результат в модели — новые столбцы и их ширина.
    fn sync(&mut self, model: &SqlQueryModel) {
        let rev = model.revision();
        if rev == self.seen {
            return;
        }
        self.seen = rev;
        let id = self.table;
        if let Some(t) = self.win.group.find_mut::<Table>(id) {
            t.set_model(Box::new(model.clone()));
            t.auto_width(200);
            t.refresh();
        }
    }
}

impl View for ConsoleWindow {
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
        let in_input = self.win.group.current_view().map(|v| v.vs().id) == Some(self.input);
        if in_input && matches!(ev, Event::KeyDown(k) if k.key == Key::Enter && k.mods == Mods::NONE) {
            ctx.post_command(CM_RUN, Info::None);
            ev.clear();
            return;
        }
        self.win.handle_window_event(ev, ctx);
    }
}

pub struct App {
    pub db: Rc<Database>,
    pub model: SqlQueryModel,
    pub window: ViewId,
    pub job: Option<QueryJob>,
}

impl App {
    fn win<'a>(&self, app: &'a mut Program) -> &'a mut ConsoleWindow {
        app.find_mut::<ConsoleWindow>(self.window).expect("окно консоли")
    }

    fn shown(&self, app: &mut Program) {
        let n = self.model.len();
        let title = if self.model.truncated() { format!("SQL — первые {n} строк") } else { format!("SQL — строк: {n}") };
        let model = self.model.clone();
        let w = self.win(app);
        w.sync(&model);
        w.set_title(&title);
    }

    pub fn run(&mut self, app: &mut Program, sql: &str) {
        let sql = sql.trim().to_string();
        if sql.is_empty() || self.job.is_some() {
            return;
        }
        // Чтение из файловой базы — в фоне. База в памяти видна только
        // своему соединению: её читаем здесь же.
        let in_memory = self.db.options().url.ends_with(":memory:");
        if is_read(&sql) && !in_memory {
            self.job = Some(QueryJob::spawn(self.db.options().clone(), &sql, Vec::new(), Some(MAX_ROWS)));
            self.win(app).set_title("SQL — выполняется… (Esc — остановить)");
            return;
        }
        let r = if is_read(&sql) {
            self.model.set_query(self.db.query(&sql).limit(MAX_ROWS)).map(|_| None)
        } else {
            self.db.query(&sql).exec().map(Some)
        };
        match r {
            Ok(None) => self.shown(app),
            Ok(Some(n)) => self.win(app).set_title(&format!("SQL — изменено строк: {n}")),
            Err(e) => {
                message_box(app, &e.to_string(), mf::ERROR | mf::OK_BUTTON);
            }
        }
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if self.job.is_some() && matches!(ev, Event::KeyDown(k) if k.key == Key::Esc) {
            *ev = Event::command_event(CM_STOP);
        }
        match ev.command() {
            Some(CM_RUN) => {
                let sql = self.win(app).sql();
                self.run(app, &sql);
            }
            Some(CM_TABLES) => {
                let sql = "SELECT name, sql FROM sqlite_master WHERE type = 'table' ORDER BY name";
                self.win(app).set_sql(sql);
                self.run(app, sql);
            }
            Some(CM_STOP) => {
                if let Some(j) = self.job.take() {
                    j.cancel();
                    self.win(app).set_title("SQL — запрос остановлен");
                }
            }
            _ => return,
        }
        ev.clear();
    }

    /// Результат фонового запроса — забрать здесь.
    fn idle(&mut self, app: &mut Program) {
        let Some(job) = self.job.as_mut() else { return };
        let Some(r) = job.poll() else { return };
        self.job = None;
        match r {
            Ok(rs) => {
                self.model.set_result(rs);
                self.shown(app);
            }
            Err(e) => {
                self.win(app).set_title("SQL — ошибка");
                message_box(app, &e.to_string(), mf::ERROR | mf::OK_BUTTON);
            }
        }
    }
}

pub fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![
        StatusItem::new("~F9~ Выполнить", kb::f(9), CM_RUN),
        StatusItem::new("~F2~ Таблицы", kb::F2, CM_TABLES),
        StatusItem::new("~Esc~ Остановить", kb::ESC, CM_STOP),
        StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT),
    ])]
}

pub fn start(app: &mut Program, db: Database) -> App {
    let model = SqlQueryModel::new();
    let r = app.desktop().group.vs.extent();
    let window = app.insert_window(ConsoleWindow::new(r, &model));
    App { db: Rc::new(db), model, window, job: None }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let url = std::env::args().nth(1).map(|p| format!("sqlite:{p}")).unwrap_or_else(|| "sqlite::memory:".into());
    let db = demo_db(&url).unwrap_or_else(|e| {
        eprintln!("{url}: {e}");
        std::process::exit(1)
    });
    let mut app = Program::with_terminal(None, Some(status()))?;
    let mut h = start(&mut app, db);
    app.put_event(Event::command_event(CM_RUN)); // сразу показать пример запроса
    app.run(&mut h);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use tvision::platform::HeadlessBackend;

    fn program(url: &str) -> (Program, App) {
        let mut b = HeadlessBackend::new(100, 25);
        // Без «Esc при простое»: он остановил бы фоновый запрос.
        b.esc_budget = 0;
        let mut app = Program::new(Box::new(b), None, Some(status()));
        let mut h = start(&mut app, demo_db(url).unwrap());
        app.put_event(Event::command_event(CM_RUN));
        app.pump(&mut h);
        app.redraw();
        (app, h)
    }

    fn title(app: &Program, h: &App) -> String {
        app.find::<ConsoleWindow>(h.window).unwrap().title().to_string()
    }

    fn set_and_run(app: &mut Program, h: &mut App, sql: &str) {
        app.find_mut::<ConsoleWindow>(h.window).unwrap().set_sql(sql);
        app.put_event(Event::command_event(CM_RUN));
        app.pump(h);
        app.redraw();
    }

    #[test]
    fn first_query_fills_table() {
        let (app, _h) = program("sqlite::memory:");
        let s = app.screen_text();
        assert!(s.contains("SQL — строк: 7") && s.contains("Токио") && s.contains("country"), "{s}");
    }

    #[test]
    fn change_and_tables() {
        let (mut app, mut h) = program("sqlite::memory:");
        set_and_run(&mut app, &mut h, "DELETE FROM cities WHERE population < 1000000");
        assert_eq!(title(&app, &h), "SQL — изменено строк: 1");
        app.put_event(Event::KeyDown(kb::F2));
        app.pump(&mut h);
        let w = app.find::<ConsoleWindow>(h.window).unwrap();
        assert_eq!(w.table().model().row_count(), 2);
        assert_eq!(w.table().model().cell(0, 0), "cities");
        assert_eq!(w.table().model().header(1), "sql");
    }

    /// Файловая база: чтение идёт в фоне, интерфейс отвечает, результат
    /// приходит в простое; больше 1000 строк — только первые.
    #[test]
    fn long_read_runs_in_background() {
        let path = std::env::temp_dir().join(format!("tvsql_console_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let url = format!("sqlite:{}", path.display());
        let (mut app, mut h) = program(&url);
        let wait = |app: &mut Program, h: &mut App| {
            let t0 = Instant::now();
            while h.job.is_some() && t0.elapsed() < Duration::from_secs(20) {
                app.pump(h);
                std::thread::sleep(Duration::from_millis(5));
            }
            app.redraw();
        };
        wait(&mut app, &mut h);
        assert_eq!(title(&app, &h), "SQL — строк: 7");
        set_and_run(
            &mut app,
            &mut h,
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 300000) SELECT x, x * x AS sq FROM n",
        );
        assert!(h.job.is_some(), "запрос ушёл в фон");
        assert!(title(&app, &h).contains("выполняется"));
        // Интерфейс жив: строка ввода принимает клавиши, пока идёт запрос.
        app.put_event(Event::KeyDown(KeyEvent::new(Key::End, Mods::NONE)));
        app.put_event(Event::KeyDown(KeyEvent::new(Key::Char(' '), Mods::NONE)));
        app.pump(&mut h);
        assert!(app.find::<ConsoleWindow>(h.window).unwrap().sql().ends_with(' '));
        wait(&mut app, &mut h);
        assert_eq!(title(&app, &h), "SQL — первые 1000 строк");
        assert_eq!(h.model.len(), MAX_ROWS);
        assert_eq!(app.find::<ConsoleWindow>(h.window).unwrap().table().model().header(1), "sq");
        // Esc — остановить: результат не придёт.
        set_and_run(&mut app, &mut h, "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 300000) SELECT x FROM n");
        app.put_event(Event::KeyDown(kb::ESC));
        app.pump(&mut h);
        assert!(h.job.is_none());
        assert_eq!(title(&app, &h), "SQL — запрос остановлен");
        assert_eq!(h.model.len(), MAX_ROWS, "прежний результат на месте");
        drop((app, h));
        let _ = std::fs::remove_file(&path);
    }
}
