# 17. Инспектор: сетка свойств, панель и мастер

В этом уроке мы построим инспектор для редактора. На экране есть объект
(форма, виджет, документ), а справа или снизу — его свойства. В
tvision-rs для этого добавлены расширения поверх классического Turbo
Vision.

**Программа урока:** `cargo run --example propgrid`

См. также галерею: `cargo run --example gallery` (вкладка «Диалоги»).

## `PropertyGrid` — сетка «имя — значение»

Две колонки, прокрутка как в списке, F2 — правка строки, пробел на
логическом свойстве переключает да/нет. Типы строк:

| `PropKind` | Поведение |
|------------|-----------|
| `Text` | правка в колонке «Значение» (Enter — сохранить, Esc — отмена) |
| `Bool` | пробел переключает; в ячейке «Да»/«Нет» |
| `Enum` | выпадающий список у значения (F2 / Enter / щелчок); Alt+↑↓ — следующий вариант |
| `ReadOnly` | только просмотр |

Сообщения владельцу:

* `cm::PROPGRID_VALUE_CHANGED` — `Info::Text { id, text }`, `text` — имя свойства;
* `cm::PROPGRID_ACTIVATED` — двойной щелчок по значению или F2.

```rust
use tvision::*;

let mut grid = PropertyGrid::new(Rect::new(1, 1, 40, 12));
grid.set_properties(vec![
    Property::text("title", "Моя форма"),
    Property::boolean("visible", true),
    Property::enum_choice("align", &["Left", "Center", "Right"], 1),
    Property::read_only("id", "button1"),
]);
```

Методы `value("имя")` и `set_value("имя", "…")` удобны, когда модель
живёт в коде приложения, а сетка — только отображение.

Текстовый редактор сетки учитывает графемы, поддерживает вставку и прокрутку
длинного значения за курсором. `valid` (кроме `cm::CANCEL`) фиксирует текущую
правку. При `set_properties` строка сохраняется по имени свойства, если оно
осталось в новом списке. Имена строк должны быть уникальны.

В TVCreator F2 сохраняет форму; для правки используются Enter/щелчок и F4.
Сохранение сначала проверяет текущий ввод. Подробности специальных редакторов,
панелей и восстановления — в [руководстве TVCreator](../../tools/tvcreator/README.md).

## `SpinBox` — счётчик ▲/▼

Компактная альтернатива ползунку для малых диапазонов (копии, размер
шрифта). Данные — `Value::Int`, при изменении — `cm::SPINBOX_CHANGED`
(`Info::Progress`).

```rust
use tvision::*;

let spin = SpinBox::new(Rect::new(10, 2, 18, 3), 1, 99).with_value(3).with_step(1, 10);
assert_eq!(spin.value(), 3);
```

В TVCreator виджет называется **Счётчик (SpinBox)**; свойства `min` и
`max` — как у ползунка.

## `Toolbar` — панель команд

Одна строка с пунктами `"~N~ew"`, разделитель `ToolbarItem::separator()`.
Щелчок, Enter или Alt+буква посылают **команду пункта** через
`post_command` (в `Info::Id` — id панели). Собирается в коде, не через
`.tvui`.

```rust
use tvision::*;

const CM_SAVE: u16 = 100;
const CM_CUT: u16 = 101;
let _bar = Toolbar::new(Rect::new(0, 0, 60, 1)).with_items(vec![
    ToolbarItem::new("~S~ave", CM_SAVE),
    ToolbarItem::separator(),
    ToolbarItem::disabled("Cut", CM_CUT),
]);
```

## `Wizard` / `WizardDialog` — мастер по шагам

В отличие от [`TabView`](26-controls.md#tabview--вкладки), шаги идут
строго вперёд и назад; при «Далее» проверяется `Group::valid` на странице.

```rust
use tvision::*;

fn run_wizard(app: &mut Program) {
    let mut w = WizardDialog::new("Установка", 52, 16);
    let p0 = w.add_step("~П~риветствие");
    w.page_mut(p0).add(StaticText::new(Rect::new(1, 1, 40, 3), "Шаг 1"));
    let (_cmd, _) = app.exec_dialog(w);
}
```

Сообщения: `cm::WIZARD_PAGE_CHANGED`, `cm::WIZARD_FINISHED`.

## `Gauge` и `Rating`

**Gauge** — полоса уровня с порогами предупреждения (как «температура» CPU).
Только отображение, данные `Value::Int`. **Rating** — звёзды 1…max,
редактирование с клавиатуры и мыши; `cm::RATING_CHANGED`.

См. вкладку «Графики» в `cargo run --example gallery`.

## `MonoColorSelector`

Порт `TMonoSelector`: сетка монохромных атрибутов BIOS и диалог
`MonoColorDialog` — см. [`gallery`](../../examples/gallery.rs) и
[справочник готовых диалогов](29-std-dialogs.md#monocolordialog--монохромный-атрибут).

## Попробуйте

1. Запустите `propgrid`, измените **title** в сетке и нажмите «Применить» на панели.
2. Откройте мастер и сравните заголовок в сетке до и после.
3. Добавьте своё свойство `read_only` с версией программы.
4. В `cargo test --example propgrid` разберите headless-тесты.

## Важно запомнить

* Сетка свойств не хранит вашу модель — синхронизацию делаете вы
  (`set_properties` / `apply_grid` / обработка сообщений).
* `SpinBox` и `Slider` оба шлют прогресс-сообщения, но данные — целое
  в допустимом диапазоне.
* Панель инструментов — обычные команды приложения (100–255 или свои
  константы), как у кнопок меню.

Подробные таблицы методов — в [справочнике элементов](26-controls.md).
