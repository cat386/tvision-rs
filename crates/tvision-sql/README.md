# tvision-sql

Слой баз данных для программ на [tvision-rs](../../README.md) по образцу
Qt SQL: соединение, запросы с параметрами, транзакции и модели, которые
показывает обычный виджет `Table`. Первая СУБД — SQLite. Внешних крейтов
нет, как и у самой tvision-rs.

| Qt                | tvision-sql                              |
|-------------------|------------------------------------------|
| `QSqlDatabase`    | `Database` — владеет соединением         |
| `QSqlQuery`       | `Query` → `ResultSet` / `Row`            |
| `QSqlDriver`      | `Driver` + `Conn`                        |
| `QSqlQueryModel`  | `SqlQueryModel` — результат запроса      |
| `QSqlTableModel`  | `SqlTableModel` — правка по ключу        |

## Подключение

```toml
[dependencies]
tvision-rs = { git = "https://github.com/cat386/tvision-rs" }
tvision-sql = { git = "https://github.com/cat386/tvision-rs" }
```

Признак `sqlite` (по умолчанию) включает драйвер SQLite и `tvision-rs/sqlite`.
Нужна системная библиотека: Windows — `winsqlite3` (есть всегда), macOS —
есть всегда, Linux — пакет `libsqlite3-dev`.

## От соединения до таблицы

```rust
use std::rc::Rc;
use tvision::*;
use tvision_sql::*;

let db = Rc::new(Database::open("sqlite:контакты.db")?);

// Запрос с параметрами: значения отдельно от текста SQL.
let row = db.query("SELECT name, email FROM contacts WHERE id = :id").bind_named("id", 7).fetch_one()?;
let name: String = row.get("name")?;
let email: Option<String> = row.get("email")?; // NULL → None

// Результат запроса — в Table.
let found = SqlQueryModel::new();
found.set_query(db.query("SELECT name, phone FROM contacts WHERE name LIKE ?").bind("А%"))?;
let table = Table::new(bounds, Box::new(found.clone()), Some(v), Some(h));

// Таблица с правкой: изменения — по первичному ключу, в транзакции.
let contacts = SqlTableModel::new(db.clone(), "contacts")?;
contacts.select()?;
let table = Table::new(bounds, Box::new(contacts.clone()), None, None).editable(true);
// … пользователь правит ячейки …
contacts.submit_all()?; // ошибка — откат, правки остаются (revert_all — отменить)
```

Транзакции: `let tx = db.transaction()?; …; tx.commit()?;` — без `commit`
(в том числе при выходе по `?`) изменения откатываются. Транзакция внутри
транзакции — точка сохранения (`SAVEPOINT`).

Ошибки: `SqlError { kind, code, message, sql }`; по `kind` (`Constraint`,
`Busy`, `Conflict`, `NoRows`, `Syntax`, `Type`…) программа решает, что
сказать пользователю.

## Как обновляется экран

Модели — «ручки» над общим состоянием (`Clone`): одна копия в `Table`,
другая у окна. `Table` спрашивает модель только о видимых ячейках и об
изменениях сама не узнаёт. Модели увеличивают `revision()` при каждом
изменении данных; окно в `AppHandler::idle` сравнивает его с запомненным
и вызывает `Table::refresh()`.

`Table::set_cell` возвращает только «принято / нет». Почему значение не
принято (не число, пустое обязательное поле, нарушен `UNIQUE` при
`EditStrategy::OnFieldChange`), говорит `SqlTableModel::last_error()`.

## Долгие запросы

Цикл событий однопоточный: запрос в обработчике команды останавливает
перерисовку и клавиши. `QueryJob::spawn(db.options().clone(), sql, params, limit)`
выполняет чтение в потоке со своим соединением; результат забирается в
`idle` (`job.poll()`), `job.cancel()` — отменить. База в памяти
(`sqlite::memory:`) видна только своему соединению — её читают синхронно
(`QueryJob` для неё сразу возвращает ошибку; проверка — `opts.is_in_memory()`).

## Примеры

```text
cargo run -p tvision-sql --example contacts       # поиск, правка, Ctrl+S — сохранить в транзакции
cargo run -p tvision-sql --example sql_console    # консоль SQL, чтение файловой базы в фоне
```

## Другие СУБД

Драйвер — тип с `Driver` (фабрика соединений) и `Conn` (соединение):
выполнить, прочитать, транзакция и точки сохранения, таблицы и столбцы,
заполнитель параметра (`?` или `$1`), кавычки имён, возможности
(`Features`). Драйверы с внешними зависимостями (PostgreSQL) — отдельными
крейтами: `Database::open_with(&PgDriver, ConnectOptions::new("postgres://…"))`.
Набор проверок контракта — `tests/contract.rs`.

## Ограничения версии 0.1

Идут от нынешнего `tvision::sqlite` и снимаются его небольшими
дополнениями:

* результат читается целиком, `limit` обрезает уже прочитанное;
* BLOB читается как текст, передать BLOB параметром нельзя;
* `QueryJob::cancel` не останавливает запрос, а только выбрасывает его
  результат (нет `sqlite3_interrupt`);
* типы столбцов результата произвольного запроса неизвестны (у таблиц —
  известны);
* несохранённые ячейки не подсвечиваются: у `Table` нет цвета ячейки от
  модели.
