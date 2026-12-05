# 14. Тестирование

Интерфейс на tvision-rs можно проверять обычными тестами `cargo test` —
без настоящего терминала. Для этого есть «невидимый» терминал
`platform::HeadlessBackend`:

* события берутся из очереди `input` (клавиши и мышь, подготовленные
  заранее);
* последний кадр хранится в памяти, его можно прочитать как текст или
  проверить по ячейкам;
* когда очередь пуста, программа считает, что пользователь бездействует;
  а чтобы тест не завис на забытом модальном окне, после нескольких
  пустых чтений терминал начинает «нажимать» Esc (не больше `esc_budget`
  раз, по умолчанию 50).

## Пример теста

```rust
use tvision::platform::{HeadlessBackend, RawEvent};
use tvision::*;

const CM_GREET: u16 = 100;

#[derive(Default)]
struct App {
    greeted: u32,
}

impl AppHandler for App {
    fn handle_event(&mut self, _app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(CM_GREET) {
            self.greeted += 1;
            ev.clear();
        }
    }
}

fn menu() -> Menu {
    Menu::new().submenu("~Ф~айл", Menu::new().item_key("~П~ривет", CM_GREET, kb::F2, "F2"))
}

fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![StatusItem::new("~F2~ Привет", kb::F2, CM_GREET)])]
}

#[test]
fn f2_greets() {
    let mut b = HeadlessBackend::new(80, 25);
    b.push_key(kb::F2); // нажатие F2
    // То же самое «сырым» событием: b.input.push_back(RawEvent::Key(kb::F2));
    let mut app = Program::new(Box::new(b), Some(menu()), Some(status()));
    let mut h = App::default();
    app.pump(&mut h); // обработать всё

    assert_eq!(h.greeted, 1);
    let screen = app.screen_text();
    let lines: Vec<&str> = screen.lines().collect();
    assert!(lines[0].starts_with("  Файл"), "строка меню: {:?}", lines[0]);
    assert!(lines[24].contains("F2 Привет"));
    // Цвет ячейки: строка меню — цвет №2 палитры приложения
    // (по умолчанию gruvbox; в классической APP_COLOR это 0x70).
    assert_eq!(app.screen().get(1, 0).attr, app.palette[1]);
}

fn main() {}
```

## Инструменты

| Что | Как |
|-----|-----|
| подготовить ввод | `HeadlessBackend::push_key(k)`, `push_click(x, y)` (нажатие + отпускание), `input.push_back(RawEvent::…)` — до `Program::new` |
| дать команду | `app.put_event(Event::command_event(cm))` |
| обработать события | `app.pump(&mut handler)` — пока очередь не опустеет; `app.step(&mut h)` — один шаг |
| экран как текст | `app.screen_text()` (строки через `\n`), `app.screen().line_text(y)` |
| ячейка | `app.screen().get(x, y)` → `Cell { ch, attr }` |
| представление | `app.find::<T>(id)` — состояние элемента, `get_data()` диалога |
| перерисовать | `app.redraw()` |

`RawEvent::Mouse { pos, buttons, mods, wheel }` описывает **состояние**
мыши: нажатие — `buttons: 1`, отпускание — следующее событие с
`buttons: 0`; движение с нажатой кнопкой — несколько событий с
`buttons: 1` и разными `pos`.

```rust
use tvision::platform::RawEvent;
use tvision::*;

fn drag(input: &mut std::collections::VecDeque<RawEvent>, from: Point, to: Point) {
    let m = |pos, buttons| RawEvent::Mouse { pos, buttons, mods: Mods::NONE, wheel: 0 };
    input.push_back(m(from, 1));
    input.push_back(m(to, 1));
    input.push_back(m(to, 0));
}
```

## Проверка модального диалога

`exec_dialog` крутит свой цикл, получая события из той же очереди
терминала. Подготовьте всё заранее: команду, которая откроет диалог,
затем ввод в диалог, затем Enter или Esc.

```rust
use tvision::platform::{HeadlessBackend, RawEvent};
use tvision::*;

const CM_ASK: u16 = 101;

#[derive(Default)]
struct Asker {
    answer: Option<String>,
}

impl AppHandler for Asker {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if ev.command() == Some(CM_ASK) {
            self.answer = input_box(app, "Вопрос", "~И~мя", "", 20);
            ev.clear();
        }
    }
}

#[test]
fn typed_answer() {
    let mut b = HeadlessBackend::new(80, 25);
    for c in "Ия".chars() {
        b.input.push_back(RawEvent::Key(KeyEvent::new(Key::Char(c), Mods::NONE)));
    }
    b.push_key(kb::ENTER); // OK по умолчанию
    let mut app = Program::new(Box::new(b), None, None);
    app.put_event(Event::command_event(CM_ASK)); // команда раньше ввода
    let mut h = Asker::default();
    app.pump(&mut h);
    assert_eq!(h.answer.as_deref(), Some("Ия"));
}

fn main() {}
```

## Фоновая работа и потоки

Окно с `exec_dialog_idle` (загрузка, копирование) закрывается само, когда
поток прислал результат. Но тестовый терминал на пустой очереди
«нажимает» Esc — а Esc в таком окне означает «Отмена», и работа
прервётся, не успев закончиться. Поэтому:

* для проверки самой работы ставьте `esc_budget = 0` — тогда окно ждёт
  потока сколько нужно;
* держите работу и показ результата в разных функциях: при
  `esc_budget = 0` забытое окно сообщения уже никто не закроет, и тест
  зависнет. Функция работы (`load_with_progress` в `json_load`) возвращает
  результат, сообщение показывает вызывающий код;
* отмену проверяйте, положив Esc в очередь: `b.input.push_back(RawEvent::Key(kb::ESC))`;
* часть работы без окна (функцию с отчётами о ходе) проверяйте напрямую —
  так видно порядок этапов и то, что ход не убывает.

```rust
use tvision::platform::{HeadlessBackend, RawEvent};
use tvision::*;

/// Программа для теста долгой операции: Esc только тот, что положен в очередь.
fn program(input: Vec<RawEvent>) -> Program {
    let mut b = HeadlessBackend::new(100, 30);
    b.input.extend(input);
    b.esc_budget = 0;
    Program::new(Box::new(b), None, None)
}
```

Команду меню или строки состояния проще всего «нажать» так:
`app.put_event(Event::command_event(CM_X)); app.step(&mut handler);` — и
сразу проверить результат (так устроены тесты `json_parse`).

Готовые образцы — тесты в конце `examples/json_load.rs`, `examples/progress.rs`
и `examples/json_parse.rs`.

## Тесты самой библиотеки

```text
cargo test --all-targets                    # библиотека, tests/ и тесты примеров
cargo test --all-targets --features sqlite  # плюс SQLite (нужна системная libsqlite3)
cargo test -p tvcreator                     # дизайнер форм
cargo test -p tvtheme                       # редактор тем
```

Среди тестов библиотеки есть случайные («фаззинг») тесты разборщиков
внешнего ввода (модуль `src/fuzz.rs`): управляющих последовательностей
терминала, JSON, файлов настроек и тем. Они строят входы из «почти
правильных» кусков и проверяют, что разбор не паникует и всегда
продвигается вперёд. Генератор детерминированный, без внешних
зависимостей; в обычном прогоне тесты укладываются в доли секунды.
Долгий прогон — переменная `TVISION_FUZZ` (во сколько раз больше
итераций); переполнения ловятся только в отладочной сборке, поэтому без
`--release`:

```text
TVISION_FUZZ=50 cargo test --lib fuzz
```

**Снимки экрана** (`tests/snapshots.rs`) страхуют вид элементов при
переделках кода: `ListBox`, `Table`, `TreeView`, `Outline`, `HexView`,
`CommandPalette`, `Editor` и `FilePanel` рисуются после набора клавиш, и
текст с цветом каждой ячейки сравнивается с эталоном в
`tests/snapshots/`. Если вид изменился намеренно, эталоны пересоздаются:

```text
UPDATE_SNAPSHOTS=1 cargo test --test snapshots
```

Где что лежит в исходниках — в главе [Справочник по исходникам](19-sources.md).

CI (`.github/workflows/ci.yml`) на каждый push в `main`/`master` и на
pull request запускает:

* `cargo test --workspace --all-targets` на Linux, Windows и macOS —
  библиотека, TVCreator и редактор тем;
* `cargo test --all-targets --features sqlite` на Linux;
* `cargo +1.90 check --workspace --all-targets --features sqlite` —
  минимальная поддерживаемая версия Rust;
* `cargo fmt --all -- --check` и
  `cargo clippy --all-targets --workspace --features sqlite -- -D warnings`.

Версия компилятора для разработки закреплена в `rust-toolchain.toml`
(stable с `rustfmt` и `clippy`), `Cargo.lock` хранится в репозитории.
Каждый блок `unsafe` в библиотеке должен иметь комментарий `// SAFETY:`
— это проверяет clippy (`undocumented_unsafe_blocks`).

## Советы

* Проверяйте **данные** (`get_data`, поля представлений), а не только
  текст экрана: экран меняется при любой правке раскладки.
* Для экрана сравнивайте подстроки (`contains`), а не строки целиком.
* Буфер обмена у тестового терминала — внутренний, системный не
  трогается.
* `HeadlessBackend::new(w, h)` — любого размера; маленький экран полезен,
  чтобы проверить поведение при нехватке места.
