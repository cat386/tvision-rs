//! Соединение ([`Database`], аналог `QSqlDatabase`), запрос ([`Query`],
//! аналог `QSqlQuery`) и транзакция ([`Transaction`]).

use std::cell::{Cell, RefCell};

use crate::sql::driver::{builtin, Conn, ConnectOptions, Driver, Features, SavepointOp};
use crate::sql::error::{ErrorKind, Result, SqlError};
use crate::sql::params;
use crate::sql::value::{ColumnInfo, ResultSet, Row, SqlValue, ToSql};

/// Открытая база данных.
///
/// Владеет соединением; закрывает его, когда исчезает. Реестра соединений
/// по имени, как в Qt, нет: приложение держит `Rc<Database>` и раздаёт
/// клоны моделям. `Database` не переносится между потоками — фоновый поток
/// открывает своё соединение по [`Database::options`] (см. [`crate::sql::QueryJob`]).
pub struct Database {
    conn: RefCell<Box<dyn Conn>>,
    opts: ConnectOptions,
    /// Открытые транзакции снизу вверх (1-я — `BEGIN`, дальше — `SAVEPOINT`):
    /// у каждой свой номер, чтобы «осиротевшая» вложенная транзакция не
    /// откатила чужую, открытую позже на том же уровне.
    open: RefCell<Vec<u64>>,
    next_serial: Cell<u64>,
}

impl Database {
    /// Открыть по URL встроенным драйвером: `sqlite:контакты.db`,
    /// `sqlite::memory:`.
    pub fn open(url: &str) -> Result<Database> {
        Database::connect(&ConnectOptions::new(url))
    }

    /// Открыть по параметрам (драйвер — из параметров или по схеме URL).
    pub fn connect(opts: &ConnectOptions) -> Result<Database> {
        let driver = opts
            .driver
            .clone()
            .or_else(|| builtin(opts.scheme()))
            .ok_or_else(|| SqlError::new(ErrorKind::Connect, format!("нет драйвера для «{}:»", opts.scheme())))?;
        Database::open_with(driver.as_ref(), opts.clone())
    }

    /// Открыть своим драйвером (например, из крейта для PostgreSQL).
    pub fn open_with(driver: &dyn Driver, opts: ConnectOptions) -> Result<Database> {
        let conn = driver.connect(&opts)?;
        Ok(Database { conn: RefCell::new(conn), opts, open: RefCell::new(Vec::new()), next_serial: Cell::new(1) })
    }

    /// Параметры, по которым открыта база (для фонового потока).
    pub fn options(&self) -> &ConnectOptions {
        &self.opts
    }

    pub fn driver_name(&self) -> &'static str {
        self.conn.borrow().driver_name()
    }

    pub fn features(&self) -> Features {
        self.conn.borrow().features()
    }

    /// Запрос; параметры — через [`Query::bind`] / [`Query::bind_named`].
    pub fn query(&self, sql: &str) -> Query<'_> {
        Query { db: self, sql: sql.to_string(), positional: Vec::new(), named: Vec::new(), limit: None }
    }

    /// Команда без результата с позиционными параметрами `?`; число
    /// изменённых строк.
    pub fn exec(&self, sql: &str, params: &[&dyn ToSql]) -> Result<u64> {
        let mut q = self.query(sql);
        q.positional = params.iter().map(|p| p.to_value()).collect();
        q.exec()
    }

    /// Начать транзакцию. Внутри другой транзакции — точка сохранения
    /// (`SAVEPOINT`). Без [`Transaction::commit`] изменения откатываются.
    pub fn transaction(&self) -> Result<Transaction<'_>> {
        let level = self.depth() + 1;
        {
            let mut c = self.conn.borrow_mut();
            if level == 1 {
                c.begin()?;
            } else {
                if !c.features().savepoints {
                    return Err(SqlError::usage("драйвер не поддерживает вложенные транзакции"));
                }
                c.savepoint(&savepoint_name(level), SavepointOp::Create)?;
            }
        }
        let serial = self.next_serial.get();
        self.next_serial.set(serial + 1);
        self.open.borrow_mut().push(serial);
        Ok(Transaction { db: self, level, serial, done: false })
    }

    /// Идёт ли транзакция.
    pub fn in_transaction(&self) -> bool {
        self.depth() > 0
    }

    /// Сколько транзакций открыто (с вложенными).
    fn depth(&self) -> u32 {
        self.open.borrow().len() as u32
    }

    pub fn tables(&self) -> Result<Vec<String>> {
        self.conn.borrow_mut().tables()
    }

    pub fn columns(&self, table: &str) -> Result<Vec<ColumnInfo>> {
        self.conn.borrow_mut().columns(table)
    }

    /// Имя таблицы или столбца в кавычках драйвера.
    pub fn quote_ident(&self, name: &str) -> String {
        self.conn.borrow().quote_ident(name)
    }

    /// Номер последней вставленной строки (если драйвер умеет).
    pub fn last_insert_id(&self) -> Option<i64> {
        self.conn.borrow_mut().last_insert_id()
    }

    /// Функция остановки текущего запроса из другого потока (если драйвер
    /// умеет, см. [`Features::interrupt`]).
    pub fn interrupt_handle(&self) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        self.conn.borrow().interrupt_handle()
    }

    fn prepare(&self, q: &Query<'_>) -> Result<(String, Vec<SqlValue>)> {
        let c = self.conn.borrow();
        params::bind(&q.sql, &q.positional, &q.named, &|n| c.placeholder(n)).map_err(|e| e.with_sql(&q.sql))
    }
}

fn savepoint_name(level: u32) -> String {
    format!("tvsql_{level}")
}

/// Запрос с параметрами. Значения всегда передаются отдельно от текста
/// SQL — кавычки в данных ничего не ломают.
///
/// ```
/// # use tvision::sql::*;
/// let db = Database::open("sqlite::memory:").unwrap();
/// db.exec("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT, email TEXT)", &[]).unwrap();
/// db.query("INSERT INTO t (name) VALUES (:name)").bind_named("name", "О'Нил").exec().unwrap();
/// let row = db.query("SELECT name, email FROM t WHERE id = ?").bind(1).fetch_one().unwrap();
/// assert_eq!(row.get::<String>("name").unwrap(), "О'Нил");
/// assert_eq!(row.get::<Option<String>>("email").unwrap(), None); // NULL
/// ```
#[must_use = "запрос выполняется методами fetch_* или exec"]
pub struct Query<'db> {
    db: &'db Database,
    sql: String,
    positional: Vec<SqlValue>,
    named: Vec<(String, SqlValue)>,
    limit: Option<usize>,
}

impl<'db> Query<'db> {
    /// Следующее значение для `?` (или `?N` / `$N` по номеру).
    pub fn bind<T: ToSql>(mut self, v: T) -> Self {
        self.positional.push(v.to_value());
        self
    }

    /// Значение для `:имя` (`@имя`, `$имя`) — имя без префикса.
    pub fn bind_named<T: ToSql>(mut self, name: &str, v: T) -> Self {
        let name = name.trim_start_matches([':', '@', '$']).to_string();
        let v = v.to_value();
        match self.named.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = v,
            None => self.named.push((name, v)),
        }
        self
    }

    /// Читать не больше `n` строк; если их больше — `ResultSet::truncated`.
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }

    pub fn sql(&self) -> &str {
        &self.sql
    }

    /// Все строки результата.
    pub fn fetch_all(self) -> Result<ResultSet> {
        let (sql, vals) = self.db.prepare(&self)?;
        self.db.conn.borrow_mut().query(&sql, &vals, self.limit)
    }

    /// Первая строка или `None`.
    pub fn fetch_optional(self) -> Result<Option<Row>> {
        Ok(self.limit(1).fetch_all()?.rows.into_iter().next())
    }

    /// Ровно одна строка нужна: ноль строк — [`ErrorKind::NoRows`].
    pub fn fetch_one(self) -> Result<Row> {
        let sql = self.sql.clone();
        self.fetch_optional()?.ok_or_else(|| SqlError::new(ErrorKind::NoRows, "запрос не вернул ни одной строки").with_sql(&sql))
    }

    /// Выполнить команду (`INSERT`, `UPDATE`, `DELETE`, `CREATE`…); число
    /// изменённых строк.
    pub fn exec(self) -> Result<u64> {
        let (sql, vals) = self.db.prepare(&self)?;
        self.db.conn.borrow_mut().execute(&sql, &vals)
    }
}

/// Транзакция: [`commit`](Transaction::commit) сохраняет, а
/// [`rollback`](Transaction::rollback) или просто удаление (в том числе
/// при выходе по `?`) — откатывает.
#[must_use = "без commit() транзакция откатится"]
pub struct Transaction<'db> {
    db: &'db Database,
    level: u32,
    serial: u64,
    done: bool,
}

impl Transaction<'_> {
    pub fn database(&self) -> &Database {
        self.db
    }

    /// Этот уровень ещё открыт (его не откатили вместе с внешним).
    fn is_open(&self) -> bool {
        self.db.open.borrow().get(self.level as usize - 1) == Some(&self.serial)
    }

    fn check_order(&self) -> Result<()> {
        if !self.is_open() {
            return Err(SqlError::usage("транзакция уже отменена вместе с внешней"));
        }
        if self.db.depth() != self.level {
            return Err(SqlError::usage("сначала завершите вложенную транзакцию"));
        }
        Ok(())
    }

    /// Сохранить изменения.
    ///
    /// Пока открыта вложенная транзакция, `commit` возвращает ошибку и
    /// откатывает эту транзакцию вместе с вложенными.
    pub fn commit(mut self) -> Result<()> {
        if let Err(e) = self.check_order() {
            let _ = self.unwind();
            return Err(e);
        }
        self.done = true;
        self.db.open.borrow_mut().pop();
        let mut c = self.db.conn.borrow_mut();
        if self.level == 1 {
            if let Err(e) = c.commit() {
                // COMMIT не прошёл — транзакция может остаться открытой.
                let _ = c.rollback();
                return Err(e);
            }
            Ok(())
        } else {
            c.savepoint(&savepoint_name(self.level), SavepointOp::Release)
        }
    }

    /// Отменить изменения. Если вложенные транзакции ещё открыты, они
    /// тоже откатываются.
    pub fn rollback(mut self) -> Result<()> {
        self.unwind()
    }

    /// Откатить этот уровень и все вложенные, что ещё открыты. Счётчик
    /// глубины уменьшается, даже если драйвер вернул ошибку: иначе база
    /// навсегда осталась бы «внутри транзакции».
    fn unwind(&mut self) -> Result<()> {
        self.done = true;
        if !self.is_open() {
            return Ok(());
        }
        let mut first_err = None;
        while self.db.depth() >= self.level {
            let d = self.db.depth();
            self.db.open.borrow_mut().pop();
            let mut c = self.db.conn.borrow_mut();
            let r = if d == 1 {
                c.rollback()
            } else {
                let name = savepoint_name(d);
                c.savepoint(&name, SavepointOp::RollbackTo).and_then(|_| c.savepoint(&name, SavepointOp::Release))
            };
            if let Err(e) = r {
                first_err.get_or_insert(e);
            }
        }
        first_err.map_or(Ok(()), Err)
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        // Уровень ещё открыт (`>=`: вложенные транзакции могли пережить
        // эту — например, внешнюю удалили первой или её commit не прошёл
        // проверку порядка). Откатываем всё до этого уровня включительно.
        if !self.done {
            let _ = self.unwind();
        }
    }
}
