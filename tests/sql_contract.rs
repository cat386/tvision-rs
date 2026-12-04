//! Контракт драйвера: один набор проверок для любой СУБД.
//!
//! Сейчас прогоняется на SQLite в памяти и в файле. Драйвер другой СУБД
//! (отдельный крейт) вызывает `contract(opts)` в своих тестах со своим URL.

#![cfg(feature = "sqlite")]

use tvision::sql::*;

fn contract(opts: ConnectOptions) {
    let db = Database::connect(&opts).unwrap();
    let _ = db.exec("DROP TABLE IF EXISTS tvsql_people", &[]);
    db.exec("CREATE TABLE tvsql_people (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, age INTEGER, score REAL, note TEXT)", &[]).unwrap();

    // Параметры: позиционные и по имени; кавычки и «;» в данных.
    let n = db.exec("INSERT INTO tvsql_people (name, age, score) VALUES (?, ?, ?)", &[&"О'Нил; DROP TABLE x", &30, &4.5]).unwrap();
    assert_eq!(n, 1);
    db.query("INSERT INTO tvsql_people (name, age, note) VALUES (:name, :age, :note)")
        .bind_named("name", "Аня")
        .bind_named(":age", None::<i64>)
        .bind_named("note", "")
        .exec()
        .unwrap();

    // Типизированное чтение и NULL.
    let r =
        db.query("SELECT id, name, age, score, note FROM tvsql_people WHERE name = :n").bind_named("n", "О'Нил; DROP TABLE x").fetch_one().unwrap();
    assert_eq!(r.get::<String>("name").unwrap(), "О'Нил; DROP TABLE x");
    assert_eq!(r.get::<i64>("age").unwrap(), 30);
    assert_eq!(r.get::<i32>(2usize).unwrap(), 30);
    assert_eq!(r.get::<f64>("score").unwrap(), 4.5);
    assert_eq!(r.get::<Option<String>>("note").unwrap(), None);
    let e = r.get::<String>("note").unwrap_err();
    assert!(matches!(e.kind, ErrorKind::Type { ref column } if column == "note"), "{e:?}");
    assert!(r.get::<i64>("nope").is_err());
    let a = db.query("SELECT age, note FROM tvsql_people WHERE name = ?").bind("Аня").fetch_one().unwrap();
    assert_eq!(a.get::<Option<i64>>("age").unwrap(), None);
    assert_eq!(a.get::<String>("note").unwrap(), "", "пустая строка — не NULL");

    // Пустой результат: столбцы известны, строк нет.
    let rs = db.query("SELECT id, name FROM tvsql_people WHERE age > ?").bind(100).fetch_all().unwrap();
    assert!(rs.is_empty());
    assert_eq!(rs.columns().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["id", "name"]);
    assert_eq!(db.query("SELECT 1 WHERE 0").fetch_optional().unwrap(), None);
    assert_eq!(db.query("SELECT 1 WHERE 0").fetch_one().unwrap_err().kind, ErrorKind::NoRows);

    // limit.
    let rs = db.query("SELECT name FROM tvsql_people ORDER BY id").limit(1).fetch_all().unwrap();
    assert_eq!((rs.len(), rs.truncated), (1, true));
    let rs = db.query("SELECT name FROM tvsql_people").limit(5).fetch_all().unwrap();
    assert_eq!((rs.len(), rs.truncated), (2, false));

    // Классы ошибок.
    assert_eq!(db.exec("SELEKT 1", &[]).unwrap_err().kind, ErrorKind::Syntax);
    assert_eq!(db.exec("SELECT * FROM tvsql_nope", &[]).unwrap_err().kind, ErrorKind::Syntax);
    let e = db.exec("INSERT INTO tvsql_people (name) VALUES (?)", &[&"Аня"]).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Constraint);
    assert!(e.code.is_some() && e.sql.as_deref().is_some_and(|s| s.contains("INSERT")), "{e:?}");
    assert_eq!(db.exec("INSERT INTO tvsql_people (name) VALUES (NULL)", &[]).unwrap_err().kind, ErrorKind::Constraint);
    assert_eq!(db.query("SELECT ?").fetch_all().unwrap_err().kind, ErrorKind::Usage);

    // Транзакции: удаление без commit — откат; вложенные — точки сохранения.
    let count = |db: &Database| db.query("SELECT count(*) FROM tvsql_people").fetch_one().unwrap().get::<i64>(0usize).unwrap();
    {
        let _tx = db.transaction().unwrap();
        db.exec("DELETE FROM tvsql_people", &[]).unwrap();
        assert_eq!(count(&db), 0);
    }
    assert_eq!(count(&db), 2, "транзакция без commit откатилась");
    let r: Result<()> = (|| {
        let tx = db.transaction()?;
        db.exec("INSERT INTO tvsql_people (name) VALUES ('Боря')", &[])?;
        db.exec("INSERT INTO tvsql_people (name) VALUES ('Боря')", &[])?; // UNIQUE — ошибка
        tx.commit()
    })();
    assert_eq!(r.unwrap_err().kind, ErrorKind::Constraint);
    assert_eq!(count(&db), 2, "ошибка внутри — откат всего");
    assert!(!db.in_transaction());

    let outer = db.transaction().unwrap();
    db.exec("INSERT INTO tvsql_people (name) VALUES ('Вера')", &[]).unwrap();
    {
        let inner = db.transaction().unwrap();
        db.exec("INSERT INTO tvsql_people (name) VALUES ('Гена')", &[]).unwrap();
        // Внешнюю нельзя завершить раньше внутренней.
        inner.rollback().unwrap();
    }
    let inner = db.transaction().unwrap();
    db.exec("INSERT INTO tvsql_people (name) VALUES ('Даша')", &[]).unwrap();
    inner.commit().unwrap();
    outer.commit().unwrap();
    let names: Vec<String> =
        db.query("SELECT name FROM tvsql_people ORDER BY id").fetch_all().unwrap().rows.iter().map(|r| r.get::<String>(0usize).unwrap()).collect();
    assert_eq!(names[2..], ["Вера".to_string(), "Даша".into()], "внутренняя откатилась, вторая сохранилась");

    // Схема: таблицы и столбцы с ключом.
    assert!(db.tables().unwrap().contains(&"tvsql_people".to_string()));
    let cols = db.columns("tvsql_people").unwrap();
    assert_eq!(cols[0].name, "id");
    assert_eq!(cols[0].primary_key, 1);
    assert!(cols[1].not_null && cols[1].primary_key == 0);
    assert_eq!(cols[2].affinity(), Affinity::Integer);
    assert_eq!(db.columns("tvsql_nope").unwrap_err().kind, ErrorKind::Syntax);
    db.exec("DROP TABLE tvsql_people", &[]).unwrap();
}

#[test]
fn sqlite_in_memory() {
    contract(ConnectOptions::new("sqlite::memory:"));
}

#[test]
fn sqlite_file() {
    let path = std::env::temp_dir().join(format!("tvsql_contract_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    contract(ConnectOptions::new(&format!("sqlite:{}", path.display())));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn unknown_scheme_and_bad_file() {
    let e = Database::open("oracle://x").err().unwrap();
    assert_eq!(e.kind, ErrorKind::Connect);
    assert!(e.message.contains("oracle"), "{e}");
    let dir = std::env::temp_dir().join(format!("tvsql_no_such_dir_{}", std::process::id()));
    let e = Database::open(&format!("sqlite:{}", dir.join("x").join("a.db").display())).err().unwrap();
    assert_eq!(e.kind, ErrorKind::Connect, "{e}");
}

#[test]
fn query_job_runs_in_background() {
    let path = std::env::temp_dir().join(format!("tvsql_job_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let db = Database::open(&format!("sqlite:{}", path.display())).unwrap();
    db.exec("CREATE TABLE n (x INTEGER)", &[]).unwrap();
    db.exec("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c WHERE x < 5000) INSERT INTO n SELECT x FROM c", &[]).unwrap();
    let job = QueryJob::spawn(db.options().clone(), "SELECT x FROM n WHERE x > ? ORDER BY x", vec![SqlValue::Int(10)], Some(1000));
    let rs = job.wait().unwrap();
    assert_eq!((rs.len(), rs.truncated), (1000, true));
    assert_eq!(rs.rows[0].get::<i64>("x").unwrap(), 11);
    // Ошибка в потоке приходит обычной ошибкой.
    let mut job = QueryJob::spawn(db.options().clone(), "SELECT nope FROM n", vec![], None);
    let r = loop {
        if let Some(r) = job.poll() {
            break r;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(r.unwrap_err().kind, ErrorKind::Syntax);
    // Отменённый — результата нет.
    let mut job = QueryJob::spawn(db.options().clone(), "SELECT x FROM n", vec![], None);
    job.cancel();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(job.poll().is_none() && !job.is_running());
    drop(db);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn outer_transaction_closed_first_rolls_back_everything() {
    let db = Database::open("sqlite::memory:").unwrap();
    db.exec("CREATE TABLE t (x INTEGER)", &[]).unwrap();
    // Внешнюю удалили раньше вложенной: откатываются обе, база не
    // остаётся «внутри транзакции».
    {
        let outer = db.transaction().unwrap();
        db.exec("INSERT INTO t VALUES (1)", &[]).unwrap();
        let inner = db.transaction().unwrap();
        db.exec("INSERT INTO t VALUES (2)", &[]).unwrap();
        drop(outer);
        assert!(!db.in_transaction());
        // Вложенная уже отменена вместе с внешней.
        assert_eq!(inner.commit().unwrap_err().kind, ErrorKind::Usage);
    }
    assert_eq!(db.query("SELECT count(*) FROM t").fetch_one().unwrap().get::<i64>(0usize).unwrap(), 0);

    // commit внешней при открытой вложенной: ошибка и полный откат.
    let outer = db.transaction().unwrap();
    db.exec("INSERT INTO t VALUES (3)", &[]).unwrap();
    let stale = db.transaction().unwrap();
    assert_eq!(outer.commit().unwrap_err().kind, ErrorKind::Usage);
    assert!(!db.in_transaction());

    // «Осиротевшая» вложенная не трогает новую транзакцию того же уровня.
    let fresh = db.transaction().unwrap();
    let fresh_inner = db.transaction().unwrap();
    db.exec("INSERT INTO t VALUES (4)", &[]).unwrap();
    drop(stale);
    assert!(db.in_transaction());
    fresh_inner.commit().unwrap();
    fresh.commit().unwrap();
    assert!(!db.in_transaction());
    let xs: Vec<i64> = db.query("SELECT x FROM t").fetch_all().unwrap().rows.iter().map(|r| r.get(0usize).unwrap()).collect();
    assert_eq!(xs, vec![4]);

    // Явный rollback внешней откатывает и открытую вложенную.
    let outer = db.transaction().unwrap();
    let _inner = db.transaction().unwrap();
    db.exec("INSERT INTO t VALUES (5)", &[]).unwrap();
    outer.rollback().unwrap();
    assert!(!db.in_transaction());
    assert_eq!(db.query("SELECT count(*) FROM t").fetch_one().unwrap().get::<i64>(0usize).unwrap(), 1);
}

#[test]
fn empty_sqlite_path_is_an_error() {
    for url in ["sqlite:", "sqlite://", "sqlite:  "] {
        let e = Database::open(url).err().unwrap();
        assert_eq!(e.kind, ErrorKind::Connect, "{url}: {e}");
        assert!(e.message.contains("sqlite::memory:"), "{e}");
    }
    assert!(Database::open("sqlite::memory:").is_ok());
}

#[test]
fn query_job_refuses_in_memory_database() {
    let opts = ConnectOptions::new("sqlite::memory:");
    assert!(opts.is_in_memory());
    let e = QueryJob::spawn(opts, "SELECT 1", vec![], None).wait().unwrap_err();
    assert_eq!(e.kind, ErrorKind::Usage);
    assert!(e.message.contains("в памяти"), "{e}");
}
