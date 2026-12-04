//! Модели для `Table`: SqlQueryModel и SqlTableModel без экрана.

#![cfg(feature = "sqlite")]

use std::rc::Rc;

use tvision::sql::*;
use tvision::TableModel;

fn contacts_db() -> Rc<Database> {
    let db = Database::open("sqlite::memory:").unwrap();
    db.exec("CREATE TABLE contacts (id INTEGER PRIMARY KEY, name TEXT NOT NULL, phone TEXT UNIQUE, age INTEGER, email TEXT)", &[]).unwrap();
    for (name, phone, age) in [("Аня", "111-11-11", Some(30)), ("Боря", "222-22-22", None), ("Вера", "333-33-33", Some(25))] {
        db.exec("INSERT INTO contacts (name, phone, age) VALUES (?, ?, ?)", &[&name, &phone, &age]).unwrap();
    }
    Rc::new(db)
}

#[test]
fn query_model_shows_result() {
    let db = contacts_db();
    let m = SqlQueryModel::new();
    let rev = m.revision();
    assert_eq!(m.set_query(db.query("SELECT name AS Имя, age FROM contacts WHERE name >= :n ORDER BY name").bind_named("n", "Б")).unwrap(), 2);
    assert!(m.revision() > rev);
    let mut t: Box<dyn TableModel> = Box::new(m.clone());
    assert_eq!((t.row_count(), t.col_count()), (2, 2));
    assert_eq!(t.header(0), "Имя", "заголовок — алиас AS");
    assert_eq!(t.cell(0, 1), "·", "NULL — «·»");
    m.set_header(1, "Возраст");
    m.set_null_text("—");
    assert_eq!((t.header(1), t.cell(0, 1)), ("Возраст".to_string(), "—".to_string()));
    assert!(t.sort(1, false));
    assert_eq!(t.cell(0, 0), "Вера");
    assert_eq!(t.cell(1, 0), "Боря", "NULL при убывании — последним");
    // Пустой результат: заголовки есть, строк нет.
    m.set_query(db.query("SELECT name, phone FROM contacts WHERE 0")).unwrap();
    assert_eq!((t.row_count(), t.col_count(), t.header(1)), (0, 2, "phone".to_string()));
    // Ошибка: прежний результат остаётся.
    assert!(m.set_query(db.query("SELECT nope FROM contacts")).is_err());
    assert_eq!(t.col_count(), 2);
}

#[test]
fn table_model_edits_and_submits() {
    let db = contacts_db();
    let m = SqlTableModel::new(db.clone(), "contacts").unwrap();
    assert_eq!(m.primary_key(), vec![0]);
    m.set_filter("name LIKE :p || '%'").bind_named("p", "А");
    assert_eq!(m.select().unwrap(), 1);
    m.set_filter("");
    assert_eq!(m.select().unwrap(), 3);
    let mut t: Box<dyn TableModel> = Box::new(m.clone());
    assert!(!t.editable(0, 0), "ключ не правится");
    assert!(t.editable(0, 2));

    // Неверный ввод: false и причина.
    assert!(!t.set_cell(0, 3, "тридцать"));
    assert!(m.last_error().unwrap().message.contains("целое"));

    // Правки копятся до submit_all.
    let rev = m.revision();
    assert!(t.set_cell(0, 2, "765-43-21"));
    assert!(t.set_cell(1, 3, "41"));
    assert!(t.set_cell(2, 3, ""), "пусто в INTEGER без NOT NULL — NULL");
    assert!(m.revision() > rev);
    assert_eq!(t.cell(0, 2), "765-43-21");
    assert_eq!(t.cell(2, 3), "·");
    assert!(m.is_dirty(0, 2) && m.is_dirty_any() && m.dirty_rows() == 3);
    let in_db = |sql: &str| db.query(sql).fetch_one().unwrap().get::<Option<String>>(0usize).unwrap();
    assert_eq!(in_db("SELECT phone FROM contacts WHERE id = 1").as_deref(), Some("111-11-11"), "ещё не сохранено");
    // Сортировка с правками запрещена.
    assert!(!t.sort(1, true));

    assert_eq!(m.submit_all().unwrap(), 3);
    assert!(!m.is_dirty_any());
    assert_eq!(in_db("SELECT phone FROM contacts WHERE id = 1").as_deref(), Some("765-43-21"));
    assert_eq!(in_db("SELECT CAST(age AS TEXT) FROM contacts WHERE id = 2").as_deref(), Some("41"));
    assert_eq!(in_db("SELECT age FROM contacts WHERE id = 3"), None);

    // Отмена правок.
    assert!(t.set_cell(0, 1, "Анна"));
    m.revert_all();
    assert_eq!(t.cell(0, 1), "Аня");
    // Сортировка — запросом.
    assert!(t.sort(1, false));
    assert_eq!(t.cell(0, 1), "Вера");
}

#[test]
fn table_model_save_errors_keep_edits() {
    let db = contacts_db();
    let m = SqlTableModel::new(db.clone(), "contacts").unwrap();
    m.select().unwrap();
    // Две правки: первая нормальная, вторая нарушает UNIQUE.
    m.set_value(0, 3, SqlValue::Int(31)).unwrap();
    m.set_value(1, 2, SqlValue::from_text("333-33-33")).unwrap();
    let e = m.submit_all().unwrap_err();
    assert_eq!(e.kind, ErrorKind::Constraint);
    assert_eq!(m.last_error().unwrap().kind, ErrorKind::Constraint);
    assert!(m.is_dirty(0, 3) && m.is_dirty(1, 2), "правки остались");
    let age = db.query("SELECT age FROM contacts WHERE id = 1").fetch_one().unwrap().get::<i64>(0usize).unwrap();
    assert_eq!(age, 30, "откат: первая правка тоже не записана");
    // Исправить и сохранить.
    m.set_value(1, 2, SqlValue::from_text("444-44-44")).unwrap();
    assert_eq!(m.submit_all().unwrap(), 2);
    assert!(m.last_error().is_none());

    // Запись удалили, пока её правили, — Conflict.
    m.set_value(2, 1, SqlValue::from_text("Вероника")).unwrap();
    db.exec("DELETE FROM contacts WHERE id = 3", &[]).unwrap();
    assert_eq!(m.submit_all().unwrap_err().kind, ErrorKind::Conflict);
    assert!(m.is_dirty(2, 1));
    m.revert_all();
    assert_eq!(m.select().unwrap(), 2);
}

#[test]
fn table_model_on_field_change_and_read_only() {
    let db = contacts_db();
    let m = SqlTableModel::new(db.clone(), "contacts").unwrap().strategy(EditStrategy::OnFieldChange);
    m.select().unwrap();
    let mut t: Box<dyn TableModel> = Box::new(m.clone());
    assert!(t.set_cell(0, 3, "33"));
    assert!(!m.is_dirty_any(), "сразу в базе");
    assert_eq!(db.query("SELECT age FROM contacts WHERE id = 1").fetch_one().unwrap().get::<i64>(0usize).unwrap(), 33);
    assert!(!t.set_cell(1, 2, "111-11-11"), "дубликат телефона");
    assert_eq!(m.last_error().unwrap().kind, ErrorKind::Constraint);
    assert_eq!(t.cell(1, 2), "222-22-22", "неудачная правка отменена");

    db.exec("CREATE TABLE log (at TEXT, msg TEXT)", &[]).unwrap();
    db.exec("INSERT INTO log VALUES ('сегодня', 'запуск')", &[]).unwrap();
    let log = SqlTableModel::new(db.clone(), "log").unwrap();
    log.select().unwrap();
    assert!(log.is_read_only());
    let mut lt: Box<dyn TableModel> = Box::new(log.clone());
    assert!(!lt.editable(0, 1) && !lt.set_cell(0, 1, "x"));
    assert!(log.last_error().unwrap().message.contains("первичного ключа"));
    assert_eq!(SqlTableModel::new(db, "nope").err().unwrap().kind, ErrorKind::Syntax);
}

#[test]
fn failed_sort_keeps_previous_order() {
    let db = contacts_db();
    let m = SqlTableModel::new(db.clone(), "contacts").unwrap();
    m.select().unwrap();
    assert_eq!(m.cell(0, 1), "Аня");
    // Таблицу переименовали после чтения схемы: запрос с сортировкой падает.
    db.exec("ALTER TABLE contacts RENAME TO contacts_old", &[]).unwrap();
    let mut table_side = m.clone();
    assert!(!table_side.sort(1, false), "по имени, убывание");
    assert!(m.last_error().is_some());
    // Порядок не изменился: следующий select не применяет отвергнутую сортировку.
    db.exec("ALTER TABLE contacts_old RENAME TO contacts", &[]).unwrap();
    m.select().unwrap();
    assert_eq!(m.cell(0, 1), "Аня");
    assert!(table_side.sort(2, false), "по телефону, убывание");
    assert_eq!(m.cell(0, 1), "Вера");
}

#[test]
fn null_in_composite_key_is_saved() {
    let db = Database::open("sqlite::memory:").unwrap();
    // В SQLite составной ключ без NOT NULL допускает NULL.
    db.exec("CREATE TABLE prices (shop TEXT, item TEXT, price INTEGER, PRIMARY KEY (shop, item))", &[]).unwrap();
    db.exec("INSERT INTO prices VALUES (NULL, 'хлеб', 40), ('А', 'хлеб', 45)", &[]).unwrap();
    let db = Rc::new(db);
    let m = SqlTableModel::new(db.clone(), "prices").unwrap();
    m.select().unwrap();
    assert!(m.value(0, 0).is_null(), "строка с NULL в ключе — первая");
    m.set_value(0, 2, SqlValue::Int(42)).unwrap();
    assert_eq!(m.submit_all().unwrap(), 1);
    let p: i64 = db.query("SELECT price FROM prices WHERE shop IS NULL").fetch_one().unwrap().get(0usize).unwrap();
    assert_eq!(p, 42);
    assert_eq!(m.value(0, 2), SqlValue::Int(42), "строка перечитана");
    let other: i64 = db.query("SELECT price FROM prices WHERE shop = 'А'").fetch_one().unwrap().get(0usize).unwrap();
    assert_eq!(other, 45, "другая строка не задета");
}
