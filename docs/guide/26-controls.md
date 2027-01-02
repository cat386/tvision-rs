# Справочник: элементы управления

Запускаемые сценарии: `cargo run --example input_controls` — `Combo`,
`InputLong`, многосостоянийные флажки и `Memo` с чтением результата;
`cargo run --example lines_and_text` — `Line` и цветной текст на раскладках.
Полный [указатель примеров](../examples.md) включает события и команды запуска.

[TimePicker и DurationEdit](../time-fields.md) редактируют время суток и
длительность; оба доступны в TVCreator. Пример: `cargo run --example time_fields`.

Новые виджеты форм и их сообщения: `cargo run --example new_widgets`.
Сетка свойств, счётчик, панель и мастер — `cargo run --example propgrid`
и [урок 17](17-inspector.md).

Всё, что кладут в диалоги и окна. Координаты элементов считаются от
левого верхнего угла окна или диалога; строка 0 и столбец 0 — рамка
([урок 4](04-coordinates.md)).

На этой странице:
[`Button`](#button--кнопка) ·
[`StaticText`](#statictext--текст) ·
[`Label`](#label--подпись) ·
[`InputLine`](#inputline--строка-ввода) ·
[`InputLong`](#inputlong--поле-для-числа) ·
[`Cluster`: флажки и переключатели](#cluster--флажки-и-переключатели) ·
[`ScrollBar`](#scrollbar--полоса-прокрутки) ·
[`ListBox`](#listbox--список) ·
[`History`](#history--история-ввода) ·
[`Combo`](#combo--выпадающий-список) ·
[`ProgressBar`](#progressbar--полоса-выполнения) ·
[`Line`](#line--линия) ·
[`TabView`](#tabview--вкладки) ·
[`Splitter`](#splitter--разделитель) ·
[`CommandPalette`](#commandpalette--палитра-команд) ·
[`Slider`](#slider--ползунок) ·
[`DatePicker` и `Calendar`](#datepicker-и-calendar--дата) ·
[`Breadcrumbs`](#breadcrumbs--хлебные-крошки) ·
[`Sparkline` и `BarChart`](#sparkline-и-barchart--графики) ·
[`Spinner`](#spinner--индикатор-занятости) ·
[`HexView`](#hexview--шестнадцатеричный-просмотр) ·
[`DiffView`](#diffview--сравнение-текстов) ·
[`PropertyGrid`](#propertygrid--сетка-свойств) ·
[`Wizard`](#wizard--мастер-по-шагам) ·
[`SpinBox`](#spinbox--счётчик) ·
[`Toolbar`](#toolbar--панель-команд) ·
[`Gauge`](#gauge--индикатор-уровня) ·
[`Rating`](#rating--оценка-звёздами) ·
[`Switch`](#switch--двухпозиционный-переключатель) ·
[`SegmentedControl`](#segmentedcontrol--сегменты) ·
[`Badge`](#badge--статус) ·
[`SearchField`](#searchfield--строка-поиска) ·
[`FilePickerField`](#filepickerfield--выбор-файла) ·
[`ValidationSummary`](#validationsummary--сводка-ошибок) ·
[`Hyperlink`](#hyperlink--ссылка) ·
[`Timeline`](#timeline--лента-событий) ·
[`Accordion`](#accordion--раскрываемые-секции) ·
[`BarWidgets`](#barwidgets--виджеты-в-меню-и-строке-состояния) ·
[окна сообщений](#окна-сообщений)

---

## `Button` — кнопка

**Что это.** Кнопка с надписью. Нажатие (щелчком, пробелом, горячей
буквой или Enter для кнопки по умолчанию) посылает команду.

**Аналог:** `TButton`.

```rust
use tvision::*;

const CM_APPLY: u16 = 150;

fn buttons(d: &mut Dialog) {
    d.add(Button::new(Rect::new(4, 10, 16, 12), "O~K~", cm::OK, bf::DEFAULT)); // по Enter
    d.add(Button::new(Rect::new(18, 10, 32, 12), "~П~рименить", CM_APPLY, bf::NORMAL));
    d.add(Button::new(Rect::new(34, 10, 46, 12), "Отмена", cm::CANCEL, bf::NORMAL)); // и по Esc
}
```

**Как создать.** `Button::new(прямоугольник, надпись, команда, флаги)`.
Высота прямоугольника — **2**: вторая строка — тень кнопки.

**Что важно знать.**

* `cm::OK`, `cm::CANCEL`, `cm::YES`, `cm::NO` **закрывают** диалог.
  Другие команды идут дальше — в `AppHandler` (или в `modal_hook`, если
  диалог модальный).
* `bf::DEFAULT` — кнопка «по умолчанию», её нажимает Enter. Такая кнопка
  в диалоге одна.
* Если команда кнопки запрещена (`disable_command`), кнопка серая и не
  нажимается.

**Флаги `bf`:** `NORMAL`, `DEFAULT`, `LEFT_JUST` (надпись слева, а не по
центру), `BROADCAST` (вместо команды разослать сообщение соседям —
чтобы кнопка «поговорила» с другими элементами, не закрывая диалог),
`GRAB_FOCUS` (забирать фокус при нажатии мышью).

**Поля и методы:** `title`, `command`, `flags`, `am_default`,
`press(ctx)` — нажать из программы.

## `StaticText` — текст

**Что это.** Надпись. Длинный текст сам переносится по словам; `\n` —
новая строка; `\x03` в начале — по центру.

**Аналог:** `TStaticText` (и `TColoredText` из Dialog Design).

```rust
use tvision::*;

fn texts(d: &mut Dialog) {
    d.add(StaticText::new(Rect::new(2, 2, 40, 4), "\x03Длинный текст переносится по словам в пределах прямоугольника."));
    d.add(StaticText::colored(Rect::new(2, 5, 40, 6), "Внимание!", color::attr(14, 4))); // жёлтый на красном
}
```

* `StaticText::new(прямоугольник, текст)` — цвет как у текста диалога;
* `StaticText::colored(прямоугольник, текст, цвет)` — свой цвет;
* поля `text` и `attr` можно менять на ходу:
  `app.find_mut::<StaticText>(id).unwrap().text = "…".into()`.

`ColoredText` — другое имя того же типа.

## `Label` — подпись

**Что это.** Подпись к полю. Щелчок по ней или Alt+горячая буква
переводят курсор в поле, а пока поле в фокусе, подпись подсвечена.

**Аналог:** `TLabel`.

```rust
use tvision::*;

fn labeled(d: &mut Dialog) {
    let name = d.add(InputLine::new(Rect::new(12, 2, 40, 3), 60));
    d.add(Label::new(Rect::new(2, 2, 11, 3), "~И~мя:", Some(name))); // Alt+И → в поле
}
```

`Label::new(прямоугольник, текст, id_поля)`. Поля: `text`, `link`,
`light`.

---

## `InputLine` — строка ввода

**Что это.** Поле для одной строки текста. Умеет выделение мышью и
Shift+стрелками, копирование и вставку (в том числе из системного
буфера обмена), режим замены (Ins), историю и проверку.

**Аналог:** `TInputLine`.

```rust
use tvision::*;

fn input(d: &mut Dialog) -> ViewId {
    let mut il = InputLine::new(Rect::new(3, 2, 30, 3), 80); // не длиннее 80 символов
    il.set_text("42"); // начальный текст (выделен — набор заменит его)
    d.add(il)
}

fn read(app: &Program, id: ViewId) -> String {
    app.find::<InputLine>(id).map(|il| il.text()).unwrap_or_default()
}
```

| Метод / поле | Что |
|--------------|-----|
| `InputLine::new(прямоугольник, макс_длина)` | высота — 1; длинный текст прокручивается |
| `text()`, `set_text(s)` | текст |
| `with_validator(v)` | [проверка ввода](25-validators.md) |
| `history_id` | номер списка [истории](#history--история-ввода) |
| данные для диалога | `Value::Str(текст)` |

**Реже:** `cursor_pos()`, `set_cursor_pos(i)`, `select_all(вкл)`,
`validator`.

**Клавиши:** ←/→, Home/End, Ctrl+←/→ (по словам), Shift+стрелки
(выделить), Backspace, Del, Ins (вставка/замена), Ctrl+Y (очистить),
Ctrl+Ins (копировать), Shift+Ins (вставить), Shift+Del (вырезать).

**Пароль и автодополнение.** `.password()` скрывает символы знаком `•`
(`.password_mask('*')` — своим): текст нельзя скопировать или вырезать,
он не попадает в историю, Ctrl+←/→ прыгают сразу к краям. Поле
`reveal = true` показывает пароль как есть (кнопка «Показать»).
`.with_suggestions(&[…])` включает автодополнение: пока курсор в конце,
после текста бледно видно продолжение первого подходящего варианта (без
учёта регистра); → или End — принять, ↑ ↓ — другой вариант.
`.with_completer(|текст| …)` — то же со своей функцией вариантов (тип
функции — `Completer`).

```rust
use tvision::*;

fn login(d: &mut Dialog) -> (ViewId, ViewId) {
    let city = d.add(InputLine::new(Rect::new(12, 2, 40, 3), 40).with_suggestions(&["Москва", "Мурманск", "Казань"]));
    let pass = d.add(InputLine::new(Rect::new(12, 4, 40, 5), 64).password());
    (city, pass)
}
```

Методы: `is_password()`, `suggestions()` (подходящие варианты),
`suggestion()` (показанный), `accept_suggestion()`.

## `InputLong` — поле для числа

**Что это.** Строка ввода для целого числа в заданных пределах. Значение
— сразу число (`Value::Int`), а не строка.

**Аналог:** `TInputLong` из Dialog Design.

```rust
use tvision::*;

fn number(d: &mut Dialog) -> ViewId {
    // макс. длина 8, от −100 до 1000, можно вводить «$1F»; "Счётчик" — для сообщения об ошибке
    let n = d.add(InputLong::new(Rect::new(14, 2, 24, 3), 8, -100, 1000, il::HEX, "~С~чётчик"));
    d.add(Label::new(Rect::new(2, 2, 13, 3), "~С~чётчик", Some(n)));
    n
}

fn values() {
    let mut f = InputLong::new(Rect::new(0, 0, 10, 1), 8, 0, 100, 0, "N");
    f.set_value(500); // больше предела — обрежется
    assert_eq!(f.value(), 100);
    assert_eq!(parse_long("$1F"), Some(31)); // «$» — шестнадцатеричное
}
```

`InputLong::new(прямоугольник, макс_длина, мин, макс, флаги, название)`.
Методы `value()`, `set_value(v)`, `range_check()`. Флаги `il`: `HEX`
(можно `$1F`), `BLANK_EQ_ZERO` (пусто = 0), `DISPLAY_HEX` (показывать
в шестнадцатеричном виде). Функция `parse_long(s)` разбирает число.

---

## `Cluster` — флажки и переключатели

**Что это.** Группа вариантов. Один тип — три вида:

| Как создать | Что это | Значение |
|-------------|---------|----------|
| `Cluster::check_boxes(прямоугольник, &надписи)` | флажки `[X]` — сколько угодно | биты: бит `i` — отмечен вариант `i` |
| `Cluster::radio_buttons(прямоугольник, &надписи)` | переключатели `(•)` — ровно один | номер выбранного |
| `Cluster::multi_check_boxes(…)` | флажки с несколькими состояниями (`[ ]`, `[+]`, `[-]`) | по несколько бит на флажок |

**Аналоги:** `TCheckBoxes`, `TRadioButtons`, `TMultiCheckBoxes`. Имена
`CheckBoxes`, `RadioButtons`, `MultiCheckBoxes` тоже есть — это тот же
`Cluster`.

```rust
use tvision::*;

fn clusters(d: &mut Dialog) {
    // 4 флажка в прямоугольнике высотой 2 — два столбца по 2.
    d.add(Cluster::check_boxes(Rect::new(3, 2, 30, 4), &["~К~ниги", "~С~порт", "~М~узыка", "~И~гры"]));
    d.add(Cluster::radio_buttons(Rect::new(32, 2, 50, 4), &["~Д~а", "~Н~ет"]));
}

fn marks() {
    let mut c = Cluster::check_boxes(Rect::new(0, 0, 20, 2), &["a", "b"]);
    c.press(1); // отметить второй
    assert!(c.mark(1) && !c.mark(0));
    assert_eq!(c.value, 0b10);
}
```

**Что важно знать.**

* Высота прямоугольника — сколько вариантов в одном столбце. Если
  вариантов больше, они переходят в следующий столбец.
* Клавиши: стрелки — между вариантами, пробел — отметить, горячая буква
  — сразу нужный вариант.
* Проверить флажок `i` по значению: `value & (1 << i) != 0`.

**Поля и методы:** `value`, `sel` (вариант под курсором), `strings`,
`mark(i)`, `press(i)`, `set_button_state(маска, вкл)` (сделать варианты
недоступными), `button_state(i)`. **Реже:** `kind` (`ClusterKind`),
`enable_mask`, `multi_mark(i)`;
`Cluster::multi_check_boxes(прямоугольник, &надписи, состояний, флаги,
символы)` — флаги `cf::ONE_BIT`, `TWO_BITS`, `FOUR_BITS`, `EIGHT_BITS`
(сколько бит на флажок), символы — по одному на состояние, например
`" +-"`.

---

## `ScrollBar` — полоса прокрутки

**Что это.** Полоса с бегунком: показывает, какая часть списка видна, и
позволяет прокручивать мышью.

**Аналог:** `TScrollBar`.

**Как использовать.** Полосу создают и кладут **в то же окно или
диалог**, что и список, а её id передают списку:

```rust,ignore
let sb = d.add(ScrollBar::new(Rect::new(30, 2, 31, 8)));   // шириной 1 — вертикальная
let list = ListBox::new(Rect::new(3, 2, 30, 8), 1, Some(sb));
```

В окне удобнее `window.standard_scroll_bar(true)` — полоса сразу на
правой рамке.

Поля `value`, `min`, `max`, `pg_step`, `ar_step` и метод
`set_params(…)` — для своих прокручиваемых представлений; списки,
таблицы и редактор управляют полосой сами.

## `ListBox` — список

**Что это.** Список строк с выбором. Может быть в несколько столбцов.

**Аналог:** `TListBox`.

```rust
use tvision::*;

fn languages(d: &mut Dialog) -> ViewId {
    let sb = d.add(ScrollBar::new(Rect::new(30, 2, 31, 8)));
    let mut lb = ListBox::new(Rect::new(3, 2, 30, 8), 2, Some(sb)); // 2 столбца
    lb.set_items(["Rust", "C++", "Pascal", "Go", "Zig"].iter().map(|s| s.to_string()).collect());
    lb.focus_item(2); // выбрать «Pascal»
    d.add(lb)
}

fn chosen(d: &Dialog, id: ViewId) -> Option<String> {
    d.win.group.find::<ListBox>(id)?.selected_text().map(String::from)
}
```

| Метод / поле | Что |
|--------------|-----|
| `ListBox::new(прямоугольник, столбцов, полоса)` | |
| `set_items(строки)` | содержимое |
| `focused`, `focus_item(i)` | номер выбранной строки |
| `selected_text()` | текст выбранной строки |
| данные для диалога | `Value::Int(номер)` |

**Реже:** `items`, `top_item`, `range()`, `palette`. Пустой список
показывает `<empty>` (`listbox::EMPTY_TEXT`, с русским языком —
«<пусто>»).

**Что важно знать.** Enter и двойной щелчок рассылают сообщение
`cm::LIST_ITEM_SELECTED` соседям; буква — переход к строке на эту
букву. **Список сам не растягивается** с окном — задайте
`grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y`.

---

## `History` — история ввода

**Что это.** Маленький значок `▐↓▌` справа от строки ввода. Щелчок по
нему (или ↓ в строке) открывает список того, что вводили раньше.

**Аналог:** `THistory`.

```rust
use tvision::*;

fn with_history(d: &mut Dialog) {
    let mut il = InputLine::new(Rect::new(3, 2, 30, 3), 80);
    il.history_id = Some(5); // номер списка истории — любой, но одинаковый у значка
    let id = d.add(il);
    d.add(History::new(Rect::new(30, 2, 33, 3), id, 5)); // значок 3×1 справа
}

fn store() {
    history_add(9, "первый");
    history_add(9, "второй");
    assert_eq!(history_str(9, 0).as_deref(), Some("второй")); // 0 — самое свежее
    assert_eq!(history_count(9), 2);
}
```

**Что важно знать.** Строки запоминаются, когда нажата кнопка диалога или
фокус ушёл из поля. В каждом списке не больше 32 строк
(`history::HISTORY_LIMIT`), повтор переносится в начало.

**Функции:** `history_add(номер, строка)`, `history_count(номер)`,
`history_str(номер, i)`, `history_list(номер)`, `clear_history()`.
**Реже:** `HistoryWindow` — само всплывающее окно со списком
(`HistoryWindow::new(границы, номер)`, `selection()`); значок открывает
его сам.

## `Combo` — выпадающий список

**Что это.** Значок рядом со строкой ввода, который открывает список
готовых вариантов. Выбранный вариант попадает в строку.

**Аналог:** `TCombo` из Dialog Design.

```rust
use tvision::*;

fn city(d: &mut Dialog) {
    let il = d.add(InputLine::new(Rect::new(3, 2, 25, 3), 30));
    let mut cb = Combo::new(Rect::new(25, 2, 26, 3), il, cbx::ONLY_LIST, &["Москва", "Тверь", "Казань"]);
    cb.activate_char('▼'); // свой значок
    d.add(cb);
}
```

`Combo::new(прямоугольник, id_строки, флаги, &варианты)`. Флаги `cbx`:
`ONLY_LIST` — ввести можно **только** вариант из списка (буквы ищут по
списку); `NO_TRANSFER` — не участвовать в обмене данными диалога;
`DISPOSES_LIST` — для совместимости. Методы: `new_list(варианты)`,
`activate_char(c)`; поля `list`, `show_char`, `activate`. **Реже:**
`ComboWindow` — открывающееся окно списка (`selection()`).

---

## `ProgressBar` — полоса выполнения

**Что это.** Полоса, которая показывает, сколько работы сделано. В
оригинальном Turbo Vision её нет.

![Виды полос выполнения (пример progress, F4)](shots/r_progress.svg)

*Рис. 23. Виды полос выполнения (пример progress, F4).*

```rust
use tvision::*;

fn bars(d: &mut Dialog) {
    d.add(ProgressBar::new(Rect::new(3, 2, 43, 3), 200)); // от 0 до 200, по центру «25%»
    d.add(ProgressBar::new(Rect::new(3, 4, 43, 5), 10).with_style(ProgressStyle::Blocks).with_caption("{value} из {max} файлов"));
    d.add(ProgressBar::new(Rect::new(3, 6, 43, 7), 0).indeterminate()); // «бегающий» блок
}

fn values() {
    let mut p = ProgressBar::new(Rect::new(0, 0, 20, 1), 200);
    p.set_value(50);
    assert_eq!(p.percent(), 25);
    p.step(1000); // больше максимума — обрежется
    assert!(p.is_done());
}
```

| Метод | Что |
|-------|-----|
| `ProgressBar::new(прямоугольник, максимум)` | полоса от 0 до максимума |
| `set_value(v)`, `step(шаг)`, `value()` | значение |
| `percent()`, `fraction()`, `is_done()` | сколько сделано |
| `with_caption("{value} из {max}")` | своя надпись: `{value}`, `{min}`, `{max}`, `{percent}` |
| `with_style(ProgressStyle::Smooth / Blocks)` | плавная или блоками `█░` |
| `indeterminate()` | когда сколько осталось — неизвестно |

**Реже:** `with_range(мин, макс)`, `set_range`, `with_colors(пустая,
заполненная)` (нужно, если полоса в обычном окне, а не в диалоге),
`text()`, поля `style`, `caption`, `show_text`, `indeterminate`, `colors`;
палитра `progress::PROGRESS_PALETTE`.

**Как обновлять во время долгой работы.** В модальном диалоге —
функцией `exec_dialog_idle` ([пример](23-program.md#окна-и-диалоги)).
Если работа идёт в отдельном потоке — см. главу 7 и примеры
`examples/progress.rs`, `examples/json_load.rs`. Ещё один способ —
сообщение `ctx.message(cm::PROGRESS_SET, Info::Progress { id, value })`.

---

## `Line` — линия

**Что это.** Горизонтальная или вертикальная черта, одинарная или
двойная, — разделить диалог на части. Линии **соединяются сами**: где
они пересекаются, сходятся углом, упираются друг в друга или в рамку
окна, рисуется нужный символ, в том числе смешанный (одинарная линия в
двойную рамку — `╟`, `╤`, `╧`):

```text
╔═[■]═══════════ Свойства ═══════════════╗
║   Имя: отчёт.txt                       ║
╟────────────────┬───────────────────────╢
║  Размер:       │ Изменён:              ║
║  12 КБ         │ сегодня, 12:00        ║
╟────────────────┴───────────────────────╢
║                     OK   ▄   Отмена ▄  ║
╚════════════════════════════════════════╝
```

```rust
use tvision::*;

fn sections(d: &mut Dialog) {
    // Поперёк всего диалога, от рамки до рамки: ╟──────╢.
    d.add(Line::horizontal(Rect::new(1, 3, 41, 4)));
    // Вертикальная между столбцами: сверху ┬, снизу упирается в рамку — ╧.
    d.add(Line::vertical(Rect::new(17, 4, 18, 7)));
    // Двойная.
    d.add(Line::horizontal(Rect::new(3, 8, 20, 9)).double());
}
```

В раскладке ([урок 13](13-layouts.md)) горизонтальная линия тянется по
ширине, вертикальная — по высоте; размер не задают — `Rect::default()`.
Раскладка обычно с полями, и линия не дотянется до рамки — тогда
`.to_frame()`: линия займёт всю ширину окна (высоту — вертикальная) и
соединится с рамкой:

```rust,ignore
let top = d.add(StaticText::new(Rect::default(), "Сверху"));
let line = d.add(Line::horizontal(Rect::default()).to_frame());
let bottom = d.add(StaticText::new(Rect::default(), "Снизу"));
d.set_layout(VBox::new().margins(2, 1, 2, 0).add(top).add(line).add(bottom));
```

| Метод | Что делает |
|-------|-----------|
| `Line::horizontal(прямоугольник)`, `Line::vertical(прямоугольник)` | линия |
| `Line::new(прямоугольник)` | вертикальная, если шириной в 1 клетку и выше, чем шире |
| `.double()` | двойная (`LineStyle::Double`) |
| `.to_frame()` | от рамки до рамки окна |

**Как соединяются.** Группа (окно, диалог) рисует линии последними и
смотрит, что вокруг: пересечение — `┼`, конец на другой линии — `├ ┬`,
конец вплотную к линии поперёк или к рамке — тоже соединение, два
конца в одной клетке — угол `┌`. Свободный конец — просто черта. Цвет —
как у пассивной рамки (палитра `palettes::LINE`).

**Реже:** поля `vertical`, `style`, `to_frame`; модуль
`boxdraw` (его же повторяет `widgets::line`): `glyph(соединения)` и
`joints(символ)` — символ рамки по соединениям `Joints` = `[вверх, вниз, влево,
вправо]` (0 — нет, 1 — одинарная, 2 — двойная) и обратно, `Segment` —
отрезок линии (`start`, `len`, `vertical`, `weight` 1 или 2, `attr`),
`join_segments` — нарисовать отрезки с соединениями;
`line::segment_of(линия, dc, цвет)` — отрезок для `Line` с учётом
«до рамки», `line::join_lines(dc, отрезки)` — нарисовать их;
`DrawCtx::cell_at(x, y)` — уже нарисованная клетка.

**Своя линия.** Соединяется не только `Line`: любое представление, у
которого `joins_lines()` возвращает `true`, группа рисует после
остальных, а его отрезок берёт из `line_segment(owner)` (в координатах
владельца; `owner` — уже нарисованное окно, по нему можно найти рамку).

---

## `TabView` — вкладки

**Что это.** Несколько страниц в одном окне или диалоге; видна одна,
сверху — строка заголовков. Так устроены диалоги настроек: «Общие»,
«Редактор», «Оформление». В оригинальном Turbo Vision вкладок нет.

![Диалог с вкладками (пример tabs)](shots/r_tabs.svg)

*Рис. 24. Диалог с вкладками (пример tabs).*

Каждая страница — обычная группа (`Group`): элементы в неё добавляют
так же, как в диалог. Координаты на странице отсчитываются от её левого
верхнего угла — первой строки под линией.

```rust
use tvision::*;

fn settings() -> (Dialog, ViewId) {
    let mut d = Dialog::centered(60, 16, "Параметры");
    let mut tabs = TabView::new(Rect::new(2, 2, 58, 12));
    let w = tabs.page_size().x; // ширина страницы

    let general = tabs.add_tab("~О~бщие");
    let name = tabs.page_mut(general).add(InputLine::new(Rect::new(20, 0, w - 2, 1), 40));
    tabs.page_mut(general).add(Label::new(Rect::new(1, 0, 19, 1), "~И~мя:", Some(name)));

    let editor = tabs.add_tab("~Р~едактор");
    tabs.page_mut(editor).add(CheckBoxes::check_boxes(Rect::new(1, 0, 30, 2), &["~А~втоотступ", "~П~еренос"]));

    let later = tabs.add_tab("~Э~ксперименты");
    tabs.set_tab_disabled(later, true); // видна, но не выбирается

    d.add(tabs);
    d.add(Button::new(Rect::new(24, 13, 34, 15), "O~K~", cm::OK, bf::DEFAULT));
    (d, name)
}

fn read_name(d: &Dialog, name: ViewId) -> String {
    // `find` ищет по всему дереву — и внутри страниц вкладок.
    d.win.group.find::<InputLine>(name).map(|i| i.text()).unwrap_or_default()
}
```

**Клавиши и мышь.** Ctrl+PgDn / Ctrl+PgUp — следующая / предыдущая
вкладка (по кругу, запрещённые пропускаются), Alt+буква — вкладка с
этой горячей буквой. Обе работают и тогда, когда фокус у кнопки под
вкладками. Tab ходит по элементам страницы, а с последнего — дальше по
диалогу. Щелчок по заголовку выбирает вкладку, колесо мыши над
заголовками листает их. Если заголовки не помещаются, строка
прокручивается к активному, а по краям видны стрелки `◄ ►`.

| Метод | Что |
|-------|-----|
| `TabView::new(прямоугольник)` | пустые вкладки |
| `add_tab("~З~аголовок")` | новая вкладка, возвращает её номер |
| `page_mut(номер)`, `page(номер)` | страница (`Group`) |
| `page_size()`, `page_rect()` | размер и прямоугольник страницы |
| `active()`, `set_active(номер)` | активная вкладка (до показа диалога) |
| `select_tab(номер, ctx)` | выбрать вкладку из обработчика событий |
| `set_tab_disabled(номер, да)` | запретить вкладку |
| `.compact()` | без линии под заголовками (шапка в одну строку) |

**Сообщение.** При смене вкладки владельцу рассылается
`cm::TAB_CHANGED` с `Info::Text { id, text }`: id вкладок и заголовок
новой вкладки без тильд.

**Данные.** `get_data()` — `Value::List` страниц с данными, у каждой —
список данных её элементов. Удобнее читать элементы по id, как в
примере выше.

**Реже:** `len()`, `is_empty()`, `title(номер)`, `set_title(номер,
текст)`, `page_id(номер)`, `is_tab_disabled(номер)`, поле `group`;
палитра `TAB_VIEW_PALETTE`. Страницы — скрытые группы (`sf::VISIBLE`
снят), поэтому они не рисуются и не получают мышь. Ctrl+PgUp/PgDn
вкладки получают раньше страницы: многострочное поле на странице эти
клавиши не увидит.

Пример: `cargo run --example tabs`.

---

## `Splitter` — разделитель

**Что это.** Линия между частями окна, которую можно передвинуть мышью
или клавишами. Это [`Line`](#line--линия), которая знает своих
соседей: при сдвиге у соседей «до» неё (слева или сверху) двигается
дальний край, у соседей «после» — ближний. Как и `Line`, разделитель
сам соединяется с рамкой и другими линиями (`╤ ┴ ╟`).

![Окно из трёх частей, разделённых линиями (пример three_panes)](shots/r_panes.svg)

*Рис. 25. Окно из трёх частей, разделённых линиями (пример three_panes).*

```rust
use tvision::*;

fn two_lists(w: &mut Window) {
    let sb = w.add(ScrollBar::new(Rect::new(20, 1, 21, 15)));
    let left = w.add(ListBox::new(Rect::new(1, 1, 20, 15), 1, Some(sb)));
    let right = w.add(ListBox::new(Rect::new(22, 1, 59, 15), 1, None));
    w.add(
        Splitter::vertical(Rect::new(21, 1, 22, 15))
            .between(&[left], &[right]) // соседи слева и справа
            .moving(&[sb]) // полоса прокрутки едет вместе с линией
            .min_sizes(8, 12) // список — не уже 8, правая часть — не уже 12
            .keys(KeyEvent::new(Key::Left, Mods::CTRL), KeyEvent::new(Key::Right, Mods::CTRL)),
    );
}
```

Пока разделитель тащат мышью, он рисуется двойной линией. Двойной
щелчок возвращает его туда, где он был при создании. Клавиши
(`keys`) работают, пока окно активно, если их не забрал элемент в
фокусе.

| Метод | Что |
|-------|-----|
| `Splitter::vertical(прямоугольник)` | двигается влево-вправо (ширина 1) |
| `Splitter::horizontal(прямоугольник)` | двигается вверх-вниз (высота 1) |
| `.between(&[до], &[после])` | соседи, у которых меняется размер |
| `.moving(&[…])` | представления, которые едут целиком, не меняя размера |
| `.min_sizes(до, после)` | наименьшие размеры соседей (по умолчанию 3) |
| `.keys(назад, вперёд)` | клавиши сдвига на клетку |
| `.grow(gf::…)` | свой режим растягивания вместе с окном |
| `.double()`, `.to_frame()` | как у `Line` |
| `position()` | x вертикального или y горизонтального (для сохранения) |

**Кто двигает.** Сам разделитель только просит владельца
(`ctx.move_splitter(id, координата)`), а владелец (`Group`) ограничивает
сдвиг наименьшими размерами, двигает соседей и рассылает им
`cm::SPLITTER_MOVED` (`Info::Id` разделителя). Поэтому все соседи
должны лежать в той же группе, что и разделитель. Восстановить
сохранённое положение при построении окна —
`window.group.move_splitter(id, координата)`.

**Растягивание окна.** Вертикальный разделитель по умолчанию тянется
по высоте окна, горизонтальный — по ширине, а сам не сдвигается.
Соседям задайте `grow_mode` как обычно: правой части —
`gf::GROW_HI_X | gf::GROW_HI_Y`. Если при растягивании должна расти
верхняя часть, а нижняя — сохранять высоту, горизонтальному
разделителю и нижней части нужен ещё `gf::GROW_LO_Y`.

**Реже:** поля `line`, `before`, `after`, `moving`, `min_before`,
`min_after`; `is_vertical()`, `id()`; константа `DEFAULT_MIN_PANE`.
Если над горизонтальным разделителем стоит вертикальный, добавьте
вертикальный в соседи «до» горизонтального — тогда он укорачивается
вместе с верхней частью и линии продолжают сходиться.

Примеры: `cargo run --example splitter`; `three_panes` — окно из трёх
частей (дерево, таблица, строка фильтра), разделённых линиями.

---

## `CommandPalette` — палитра команд

**Что это.** Поиск любой команды программы по названию, как в
современных редакторах. Палитра сама собирает команды из меню и строки
состояния и показывает рядом их клавиши. Запрещённые сейчас команды в
список не попадают.

![Палитра команд: поиск по части названия](shots/r_palette.svg)

*Рис. 26. Палитра команд: поиск по части названия.*

**Подключение — одна строка.** Дайте команду `cm::COMMAND_PALETTE`
клавише в строке состояния или пункту меню. Программа сама откроет
палитру и выполнит выбранную команду: обработчик приложения получит её,
как от пункта меню.

```rust
use tvision::*;

fn status() -> Vec<StatusDef> {
    vec![StatusDef::all(vec![
        StatusItem::new("~Ctrl+P~ Команды", kb::ctrl('P'), cm::COMMAND_PALETTE),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
    ])]
}
```

**Поиск.** Буквы запроса должны встретиться в названии по порядку, но
не обязательно подряд: «схк» находит «**С**о**х**ранить **к**ак».
Выше — совпадения в начале слов и подряд идущие буквы. Запрос,
набранный не в той раскладке («ыфму»), тоже находит «Save». Недавние
команды стоят первыми. В палитре: ↑ ↓ PgUp PgDn Home End — выбор,
Backspace (Ctrl+Backspace — весь запрос), Enter — выполнить, Esc —
закрыть, двойной щелчок — выполнить.

**Своя палитра.** `CommandPalette::open_with` показывает свой список и
возвращает выбранную команду — например, «перейти к окну»:

```rust
use tvision::*;

const CM_WINDOW_BASE: u16 = 1000;

fn goto_window(app: &mut Program, windows: &[(ViewId, String)]) {
    let items: Vec<PaletteCommand> =
        windows.iter().enumerate().map(|(i, (_, title))| PaletteCommand::new(title, CM_WINDOW_BASE + i as u16)).collect();
    if let Some(c) = CommandPalette::open_with(app, items) {
        app.focus(windows[(c - CM_WINDOW_BASE) as usize].0);
    }
}
```

| Функция | Что |
|---------|-----|
| `CommandPalette::open(app)` | палитра с командами программы, возвращает выбранную команду |
| `CommandPalette::open_with(app, команды)` | палитра со своим списком |
| `CommandPalette::collect(app)` | команды программы: меню, затем строка состояния, без запрещённых |
| `PaletteCommand::new(название, команда).category("Раздел").key("F2")` | своя команда |
| `commands_from_menu(&menu)`, `commands_from_status(&defs)` | команды из меню и строки состояния |
| `fuzzy_match(запрос, текст)` | нечёткое сравнение: `Some(FuzzyMatch { score, positions })` — очки и номера совпавших символов, `None` — не подходит |

**Реже:** `CommandPalette::new(прямоугольник, команды)` — само
представление (строка поиска, линия со счётчиком и список), чтобы
вставить его в свой диалог: Enter посылает `cm::OK`, выбранное —
`selected()`; ещё `query()`, `set_query()`, `shown_count()`,
`shown_labels()`; палитра `COMMAND_PALETTE_COLORS`. Если обработчик
приложения сам обработал `cm::COMMAND_PALETTE` (вызвал `ev.clear()`),
стандартная палитра не откроется — так можно показать свою.

Пример: `cargo run --example command_palette`.

---

## `Slider` — ползунок

**Что это.** Выбор числа из диапазона перетаскиванием: громкость,
яркость, размер шрифта. Видно и значение, и его место в диапазоне.
В оригинальном Turbo Vision ползунка нет.

![Ползунок](shots/r_slider.svg)

*Рис. 27. Ползунок.*

```rust
use tvision::*;

fn volume(d: &mut Dialog) -> ViewId {
    let s = d.add(Slider::new(Rect::new(14, 2, 46, 3), 0, 100).with_value(50).with_step(1, 10).with_suffix("%"));
    d.add(Label::new(Rect::new(2, 2, 13, 3), "~Г~ромкость:", Some(s)));
    s
}

fn read(app: &Program, id: ViewId) -> i64 {
    app.find::<Slider>(id).map(|s| s.value()).unwrap_or(0)
}
```

**Клавиши и мышь.** ← ↓ / → ↑ — на шаг, PgDn / PgUp — на «страницу»
(по умолчанию десятая часть диапазона), Home / End — к краям. Щелчок
по дорожке ставит значение, ползунок можно тащить, колесо мыши — на шаг.

| Метод | Что |
|-------|-----|
| `Slider::new(прямоугольник, мин, макс)` | высота — 1; справа — число |
| `.with_value(v)`, `value()`, `set_value(v)` | значение |
| `.with_step(шаг, страница)` | шаги клавиш |
| `.with_suffix("%")`, `.hide_value()` | приписка к числу, без числа |
| данные для диалога | `Value::Int(значение)` |

**Сообщение.** При каждом изменении владельцу рассылается
`cm::SLIDER_CHANGED` с `Info::Progress { id, value }`.

**Реже:** `range()`, `change(v, ctx)` (изменить и разослать сообщение),
поля `step`, `page`, `show_value`, `suffix`; палитра `SLIDER_PALETTE`.

Пример: `cargo run --example gallery` (вкладка «Ввод»).

---

## `DatePicker` и `Calendar` — дата

**Что это.** `DatePicker` — поле даты с кнопкой `▼`: ↓, пробел, F4 или
щелчок открывают под полем календарь. `Calendar` — сама сетка месяца,
её можно поставить в окно и без поля. `Date` — дата с календарной
арифметикой без внешних библиотек.

![Вкладка «Ввод» галереи: строка с автодополнением, пароль, поле даты, календарь и ползунок](shots/r_input.svg)

*Рис. 28. Вкладка «Ввод» галереи: строка с автодополнением, пароль, поле даты, календарь и ползунок.*

```rust
use tvision::*;

fn deadline(d: &mut Dialog) -> ViewId {
    let today = Date::today();
    let id = d.add(DatePicker::new(Rect::new(12, 2, 27, 3), today.add_days(7)).with_range(today, today.add_years(1)));
    d.add(Label::new(Rect::new(2, 2, 11, 3), "~С~рок:", Some(id)));
    id
}

fn dates() {
    let d = Date::new(2026, 1, 31).unwrap();
    assert_eq!(d.add_months(1), Date::new(2026, 2, 28).unwrap()); // конец месяца
    assert_eq!(d.weekday(), 5); // 0 — понедельник, 5 — суббота
    assert_eq!(d.format(DateFormat::Dmy), "31.01.2026");
    assert_eq!(Date::parse("2026-01-31"), Some(d));
}
```

**Клавиши.** В поле: ↓ / Alt+↓ / F4 / пробел — календарь, `+` / `-` —
день, PgUp / PgDn — месяц, `T` — сегодня. В календаре: ← → — день,
↑ ↓ — неделя, PgUp / PgDn — месяц, Ctrl+PgUp / Ctrl+PgDn — год,
Home / End — начало и конец месяца, `T` — сегодня; Enter или двойной
щелчок — выбрать, Esc — отмена. Щелчок по `‹` `›` и колесо мыши листают
месяцы.

| Тип / метод | Что |
|-------------|-----|
| `DatePicker::new(прямоугольник, дата)` | поле даты (высота 1, ширина от 13) |
| `.with_format(DateFormat::Iso)` | вид даты: `Dmy` (03.12.2026), `Iso`, `Mdy` |
| `.with_range(мин, макс)` | допустимые даты |
| `date()`, `set_date(d)` | дата |
| `Calendar::new(точка, дата)` | сетка 21 × 8 (`CALENDAR_SIZE`) |
| `Date::new(г, м, д)`, `Date::today()`, `Date::parse(s)` | дата (`None`, если такой нет) |
| `add_days`, `add_months`, `add_years`, `weekday`, `is_weekend` | арифметика |
| `first_of_month`, `last_of_month`, `to_days`, `from_days` | ещё арифметика |
| данные для диалога | `Value::Str("ГГГГ-ММ-ДД")` |

**Сообщение.** При смене даты владельцу рассылается `cm::DATE_CHANGED`
с `Info::Text { id, text }` — дата в виде `ГГГГ-ММ-ДД`.

**Реже:** `CalendarPopup` — выпадающее окно с календарём; функции
`days_in_month`, `is_leap_year`, `month_name`, `weekday_names` (на
языке надписей, см. `locale`); поля `min`, `max`, `today` календаря;
палитры `CALENDAR_PALETTE`, `DATE_PICKER_PALETTE`. Неделя начинается с
понедельника.

---

## `Breadcrumbs` — хлебные крошки

**Что это.** Путь из сегментов, по которым щёлкают, чтобы подняться на
уровень выше: файловый менеджер, справка, вложенные настройки. Если
путь не помещается, начало сворачивается в `…`.

![«Хлебные крошки»: последний сегмент выбран](shots/r_crumbs.svg)

*Рис. 29. «Хлебные крошки»: последний сегмент выбран.*

```rust
use tvision::*;

fn path_bar(w: &mut Window) -> ViewId {
    w.add(Breadcrumbs::from_path(Rect::new(1, 1, 60, 2), "C:/Users/Гость/Документы"))
}

/// Обработчик своего окна: крошки только сообщают номер сегмента,
/// а что делать — решает программа.
fn on_crumb(w: &mut Window, ev: &Event, crumbs: ViewId) {
    if let Some(Message { command: cm::BREADCRUMB_SELECTED, info: Info::Progress { id, value } }) = ev.broadcast() {
        if *id == crumbs {
            if let Some(b) = w.group.find_mut::<Breadcrumbs>(crumbs) {
                let path = b.path_to(*value as usize); // "C:/Users"
                b.truncate(*value as usize);
                let _ = path; // перейти в каталог…
            }
        }
    }
}
```

**Клавиши и мышь.** ← → Home End — выбрать сегмент, Enter или пробел —
перейти к нему; щелчок по сегменту — сразу перейти.

| Метод | Что |
|-------|-----|
| `Breadcrumbs::new(прямоугольник, &["C:", "Users"])` | крошки из сегментов |
| `Breadcrumbs::from_path(прямоугольник, путь)` | из пути (`/` и `\`) |
| `.with_separator(" / ")` | свой разделитель (по умолчанию ` › `) |
| `segments()`, `set_segments(v)`, `set_path(p)` | сегменты |
| `push(s)`, `truncate(i)` | спуститься / подняться |
| `path_to(i)` | путь до сегмента `i` через `/` |

**Сообщение.** `cm::BREADCRUMB_SELECTED` с `Info::Progress { id, value }`
— номер сегмента от нуля.

**Реже:** `current()`, `segment_at(x)`; палитра `BREADCRUMBS_PALETTE`.

---

## `Sparkline` и `BarChart` — графики

**Что это.** Маленькие графики из символов блоков с точностью до 1/8
клетки. `Sparkline` — ряд значений столбиками `▁▂▄█` (одна строка или
несколько), удобна для «живых» данных: загрузка, скорость сети.
`BarChart` — горизонтальные столбики с подписями и числами.

![«Искра» загрузки, столбчатая диаграмма и индикатор занятости](shots/r_charts.svg)

*Рис. 30. «Искра» загрузки, столбчатая диаграмма и индикатор занятости.*

```rust
use tvision::*;

fn charts(w: &mut Window) -> ViewId {
    let cpu = w.add(Sparkline::new(Rect::new(1, 1, 40, 3)).with_range(0.0, 100.0));
    w.add(BarChart::new(Rect::new(1, 4, 40, 7)).with_bars(&[("Москва", 12.5), ("Казань", 6.1), ("Самара", 4.8)]).with_format(1, ""));
    cpu
}

/// Новое значение — справа, старые сдвигаются влево.
fn tick(app: &mut Program, cpu: ViewId, value: f64) {
    if let Some(s) = app.find_mut::<Sparkline>(cpu) {
        s.push(value);
    }
}
```

| Метод | Что |
|-------|-----|
| `Sparkline::new(прямоугольник)` | пустой график; видны последние значения по ширине |
| `.with_values(&[…])`, `set_values`, `push(v)`, `values()` | значения |
| `.with_range(мин, макс)` | постоянная шкала (иначе — по наибольшему видимому) |
| `BarChart::new(прямоугольник)` | строка на столбик |
| `.with_bars(&[("подпись", значение)])`, `set(подпись, значение)` | столбики |
| `.with_max(m)`, `.with_format(знаков, приписка)` | шкала и вид чисел |
| `.with_color(атрибут)` | свой цвет (у `Sparkline` и у отдельного `Bar`) |

**Реже:** `render_text()` (текст графика — для тестов), поля
`capacity` (сколько значений хранить), `bars`, `show_values`; тип `Bar`;
палитра `CHART_PALETTE`. Обновлять «живой» график удобно таймером — см.
[таймеры](23-program.md#таймеры-уведомления-и-подсказки).

---

## `Spinner` — индикатор занятости

**Что это.** Крутящийся значок и надпись — когда длительность работы
неизвестна: «Подключение…», «Поиск…». Значок меняется по часам, а
программа перерисовывает экран около десяти раз в секунду, так что
анимация идёт сама.

```rust
use tvision::*;

fn busy(d: &mut Dialog) -> ViewId {
    d.add(Spinner::new(Rect::new(2, 2, 30, 3), "Подключение…").with_style(SpinnerStyle::Dots))
}

fn done(app: &mut Program, id: ViewId, ok: bool) {
    if let Some(s) = app.find_mut::<Spinner>(id) {
        s.finish(ok, if ok { "Подключено" } else { "Нет связи" }); // ✔ или ✖
    }
}
```

Стили `SpinnerStyle`: `Dots` (`⠋⠙⠹`), `Line` (`|/-\`, для любого
шрифта), `Circle` (`◐◓◑◒`), `Bars` (`▁▃▅▇`). Методы: `start(текст)`,
`stop()`, `finish(успех, текст)`, `is_running()`, `state()`, `glyph()`.
`state()` возвращает `SpinnerState`: `Running`, `Stopped`, `Done` (`✔`),
`Failed` (`✖`). `SpinnerStyle::frames()` — кадры стиля и время кадра,
`Spinner::frame_at(стиль, прошло)` — какой кадр показывать (удобно в
тестах). Палитра — `SPINNER_PALETTE`: надпись и значок.

---

## `HexView` — шестнадцатеричный просмотр

**Что это.** Байты в три колонки: смещение, байты в шестнадцатеричном
виде и те же байты как текст. Число байт в строке подбирается по
ширине (32, 16, 8 или 4). С `editable()` байты можно менять: цифрами
`0-9 A-F` в средней колонке или символами в правой; изменённые
выделяются цветом.

![Шестнадцатеричный просмотр](shots/r_hex.svg)

*Рис. 31. Шестнадцатеричный просмотр.*

```rust
use tvision::*;

fn hex_window(bytes: Vec<u8>) -> Window {
    let mut w = Window::new(Rect::new(0, 0, 80, 20), "Байты", 0);
    let sb = w.standard_scroll_bar(true);
    let mut h = HexView::new(w.interior(), bytes, Some(sb)).editable();
    h.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
    w.add(h);
    w
}
```

**Клавиши:** стрелки, PgUp / PgDn, Home / End (строка), Ctrl+Home /
Ctrl+End (все данные); щелчок ставит курсор на байт.

| Метод | Что |
|-------|-----|
| `HexView::new(прямоугольник, байты, полоса)` | просмотр |
| `.editable()`, `.with_row(n)` | правка, байтов в строке |
| `data()`, `set_bytes(v)` | данные |
| `cursor()`, `goto(смещение)` | курсор |
| `is_modified()`, `modified()` | что изменено |

**Реже:** `row_len()`, `line_text(строка)`, поле `scroller`; палитра
`HEX_VIEW_PALETTE`.

---

## `DiffView` — сравнение текстов

**Что это.** Два текста рядом, строка к строке: совпавшие напротив друг
друга, удалённые (`-`) слева, добавленные (`+`) справа, изменённые
(`~`) — в обеих половинах. Строки сопоставляются по наибольшей общей
подпоследовательности (LCS). Обе половины прокручиваются вместе.

![Сравнение текстов: изменённые строки (~) и добавленная (+)](shots/r_diff.svg)

*Рис. 32. Сравнение текстов: изменённые строки (~) и добавленная (+).*

```rust
use tvision::*;

fn compare(old: &str, new: &str) -> Window {
    let mut w = Window::new(Rect::new(0, 0, 80, 20), "Сравнение", 0);
    let sb = w.standard_scroll_bar(true);
    let mut d = DiffView::new(w.interior(), old, new, None, Some(sb));
    d.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
    let (added, removed, changed) = d.stats();
    w.add(d);
    let _ = (added, removed, changed);
    w
}

fn count() {
    // Сравнение без показа.
    let rows = diff_lines(&["a", "b", "c"], &["a", "c", "d"]);
    assert_eq!(rows.iter().filter(|r| r.kind == DiffKind::Added).count(), 1);
}
```

**Клавиши:** ↑ ↓ PgUp PgDn — прокрутка, ← → — по горизонтали,
Ctrl+Home / Ctrl+End — начало и конец, F8 / Shift+F8 (или `n` / `p`) — к
следующему / предыдущему изменению.

| Метод | Что |
|-------|-----|
| `DiffView::new(прямоугольник, старый, новый, гор_полоса, верт_полоса)` | сравнение |
| `set_texts(старый, новый)` | новые тексты |
| `stats()` | (добавлено, удалено, изменено) |
| `hunks()`, `jump(вперёд)` | блоки изменений и переход к ним |
| `rows()` | строки сравнения (`DiffRow { kind, left, right }`) |
| `diff_lines(&a, &b)` | сравнение без показа |
| поле `colors` | `DiffColors { added, removed, changed, filler }` |

**Реже:** `DEFAULT_DIFF_COLORS`, `DIFF_MAX_CELLS` (для очень больших
текстов совпадения ищутся только в начале и конце), `diff_right_x(w)`,
палитра `DIFF_VIEW_PALETTE`.

Пример всех виджетов этой страницы ниже `CommandPalette`:
`cargo run --example gallery`. Инспектор и синхронизация с моделью:
`cargo run --example propgrid`.

---

## `PropertyGrid` — сетка свойств

**Что это.** Две колонки «Свойство / Значение» для инспектора объектов
(например, для настройки виджета). Тип строки задаётся [`PropKind`].

**Когда нужен.** Редактирование набора именованных полей без отдельного
диалога на каждое поле.

```rust
use tvision::*;

let mut g = PropertyGrid::new(Rect::new(1, 1, 50, 10));
g.set_properties(vec![
    Property::text("caption", "OK"),
    Property::boolean("enabled", true),
    Property::enum_choice("align", &["Left", "Center", "Right"], 0),
    Property::read_only("class", "Button"),
]);
```

| Клавиша / мышь | Действие |
|----------------|----------|
| ↑ ↓ PgUp PgDn | строка |
| F2 / Enter | правка текста в ячейке; для `Enum` — выпадающий список |
| печать на строке `Text` | сразу начать правку в ячейке |
| пробел | переключить `Bool` |
| Alt+↑ / Alt+↓ | на строке `Enum` — предыдущий / следующий вариант |
| двойной щелчок по значению | как F2; для `Enum` хватает одного щелчка по значению |

Сообщения: `cm::PROPGRID_VALUE_CHANGED`, `cm::PROPGRID_ACTIVATED`.

**Реже:** `name_width`, палитра `PROPGRID_PALETTE`.

---

## `Wizard` — мастер по шагам

**Что это.** [`Wizard`] внутри [`WizardDialog`]: кнопки «Назад», «Далее» /
«Готово», заголовок «Шаг N из M».

```rust
use tvision::*;

fn run_wizard(app: &mut Program) {
    let mut w = WizardDialog::new("Мастер", 48, 14);
    let p = w.add_step("~И~мя");
    w.page_mut(p).add(InputLine::new(Rect::new(1, 1, 30, 2), 40));
    let (_cmd, _) = app.exec_dialog(w);
}
```

`cm::WIZARD_PAGE_CHANGED` (`Info::Progress` — номер страницы),
`cm::WIZARD_FINISHED` при «Готово».

---

## `SpinBox` — счётчик

**Что это.** Число и кнопки ▲/▼ на одной строке; аналог «спиннера» в
формах Delphi/Qt.

```rust
use tvision::*;

let s = SpinBox::new(Rect::new(10, 2, 20, 3), 0, 10).with_value(5);
assert_eq!(s.value(), 5);
```

↑/↓ — шаг, PgUp/PgDn — страница, Home/End — края; `cm::SPINBOX_CHANGED`;
данные `Value::Int`. В TVCreator — виджет **spinbox** (`min` / `max`).

---

## `Toolbar` — панель команд

**Что это.** Горизонтальный ряд подписей-кнопок; Alt+горячая буква, ←/→
при фокусе. Команда пункта уходит в очередь как у [`Button`].

```rust
use tvision::*;

const CM_OPEN: u16 = 100;
const CM_SAVE: u16 = 101;
let _bar = Toolbar::new(Rect::new(0, 0, 50, 1)).with_items(vec![
    ToolbarItem::new("~O~pen", CM_OPEN),
    ToolbarItem::separator(),
    ToolbarItem::new("~S~ave", CM_SAVE),
]);
```

Палитра `TOOLBAR_PALETTE`. В дизайнер форм не входит — собирается в коде.

---

## `Gauge` — индикатор уровня

Полоса `█`/`░` с процентами справа. Цвет заполнения по порогам
`with_thresholds(70, 90)` (норма / предупреждение / критично). Не для
хода задачи — см. [`ProgressBar`](#progressbar--полоса-выполнения).

```rust
use tvision::*;

let g = Gauge::new(Rect::new(1, 1, 40, 2), 0, 100).with_value(82).with_thresholds(70, 90);
assert_eq!(g.value(), 82);
```

В TVCreator — **gauge**, свойство «Максимум». Данные `Value::Int`.

---

## `Rating` — оценка звёздами

`★` / `☆`, подпись `3/5`. ←/→, цифры, щелчок. `cm::RATING_CHANGED`.

```rust
use tvision::*;

let r = Rating::new(Rect::new(1, 1, 16, 2), 5).with_value(3);
assert_eq!(r.value(), 3);
```

TVCreator: **rating**, «Звёзд (max)» 1…10.

---

## `Switch` — двухпозиционный переключатель

Компактный флажок с явным состоянием `ВКЛ`/`ВЫКЛ`. Пробел, Enter или
щелчок переключают; ← выключает, → включает. Данные — `Value::U32`
(1 / 0); `set_data` принимает и `Value::Int`. Сообщение —
`cm::SWITCH_CHANGED` (`Info::Progress`: 1 или 0).

```rust
use tvision::*;

let s = Switch::new(Rect::new(1, 1, 24, 2))
    .with_label("Автосохранение")
    .with_value(true);
assert!(s.is_on());
```

**Реже:** `with_text("Да", "Нет")`, `set_on`, `toggle`, палитра
`SWITCH_PALETTE`. В TVCreator — **switch** (`text`, `default`).

---

## `SegmentedControl` — сегменты

Выбор одного режима из короткого ряда: «День / Неделя / Месяц».
←/→ (по кругу) и щелчок. Недоступный сегмент — `Segment::disabled`.
Сообщение — `cm::SEGMENT_CHANGED` (номер сегмента). Данные —
`Value::U32`.

```rust
use tvision::*;

let c = SegmentedControl::new(
    Rect::new(1, 1, 30, 2),
    &[Segment::new("День"), Segment::new("Неделя"), Segment::disabled("Месяц")],
);
assert_eq!(c.selected(), 0);
```

В TVCreator — **segmented**, пункты `items`.

---

## `Badge` — статус

Короткая метка состояния или счётчика (`✓ Готово`, `3 Новое`). Фокуса
не получает и событий не шлёт. Тон: `BadgeTone::{Neutral, Success,
Warning, Error, Info}`.

```rust
use tvision::*;

let b = Badge::new(Rect::new(1, 1, 12, 2), "Готово").with_tone(BadgeTone::Success);
assert_eq!(b.text(), "Готово");
```

В TVCreator — **badge**, свойства `text` и `tone` (0…4).

---

## `SearchField` — строка поиска

Строка ввода с подсказкой, пока поле пустое и без фокуса. Enter шлёт
`cm::SEARCH_CHANGED` (`Info::Text` — текущий запрос). Esc и Ctrl+L
очищают поле и шлют пустую строку. Данные — `Value::Str`.

```rust
use tvision::*;

let s = SearchField::new(Rect::new(1, 1, 28, 2), 40).with_placeholder("Найти…");
assert!(s.text().is_empty());
```

В TVCreator — **search** (`text` — подсказка, `max_len`).

---

## `FilePickerField` — выбор файла

Строка пути и кнопка «…»: она открывает обычный [`FileDialog`]. Enter в
фокусе тоже открывает диалог. После выбора файла в диалоге —
`cm::FILE_PICKER_CHANGED`. Правка пути в строке сама сообщения не шлёт.
Данные — `Value::Str`.

```rust
use tvision::*;

let f = FilePickerField::new(Rect::new(1, 1, 36, 2), "*.txt", 80);
assert!(f.text().is_empty());
```

В TVCreator — **filepicker** (`text` — шаблон, `max_len`).

---

## `ValidationSummary` — сводка ошибок

Список текстов ошибок формы. Enter или двойной щелчок по пункту шлёт
`cm::VALIDATION_SELECTED` (`Info::Progress` — номер ошибки). Данные —
`Value::List` из текстов ошибок (`Value::Str`).

```rust
use tvision::*;

let mut v = ValidationSummary::new(Rect::new(1, 1, 36, 5));
v.set_errors(vec!["Имя пусто".into(), "Число вне диапазона".into()]);
assert_eq!(v.errors().len(), 2);
```

В TVCreator — **validation**, пункты `items` (для образца формы).

---

## `Hyperlink` — ссылка

Однострочная надпись с горячей буквой. Браузер не открывается: активация
(Enter, пробел, щелчок, Alt+буква) шлёт `cm::HYPERLINK_ACTIVATED`
(`Info::Text` — URL). Что сделать с адресом, решает программа.

```rust
use tvision::*;

let h = Hyperlink::new(Rect::new(1, 1, 20, 2), "~С~правка", "https://example.com");
assert_eq!(h.url, "https://example.com");
```

В TVCreator — **hyperlink** (`text` — надпись, первый пункт `items` — URL).

---

## `Timeline` — лента событий

Ограниченный список записей со временем. Новые строки добавляют
`push` / `push_text`; лишние старые отбрасываются. Выбор строки — стрелки
или щелчок; Enter, пробел или двойной щелчок шлют
`cm::TIMELINE_SELECTED` (номер записи). Данные — `Value::List` строк
`секунды_Unix\nтекст`.

```rust
use tvision::*;

let mut t = Timeline::new(Rect::new(1, 1, 36, 6), 50);
t.push_text("форма сохранена");
assert_eq!(t.len(), 1);
```

В TVCreator — **timeline** (`max` — предел записей, `items` — начальные
строки).

---

## `Accordion` — раскрываемые секции

Заголовки с текстом под ними. Пробел, Enter или щелчок раскрывают
секцию; ↑/↓ ходят по заголовкам. Сообщение — `cm::ACCORDION_CHANGED`
(номер секции). Данные — `Value::List` из `Value::U32` (1 — секция
раскрыта, 0 — свёрнута).

```rust
use tvision::*;

let a = Accordion::new(
    Rect::new(1, 1, 36, 8),
    &[AccordionSection::open("Общие", "Имя и путь"), AccordionSection::new("Сеть", "Прокси")],
);
assert!(a.is_open(0));
```

В TVCreator — **accordion**, пункты `items` вида `заголовок|текст`.

---

## `BarWidgets` — виджеты в меню и строке состояния

Однострочный контейнер для `MenuBar` и `StatusLine`: индикатор, счётчик,
кнопка. Ширину задают в колонках (`add(widget, width)`), выравнивание —
`BarAlignment::{Left, Right}`. При нехватке места скрывается хвост;
штатные пункты меню и строки состояния имеют приоритет.

Tab обходит видимые элементы, Esc возвращает фокус рабочему столу.
Подробнее — [глава о меню](../06-menus.md#однострочные-контейнеры) и
`cargo run --example bar_widgets`.

---

## Окна сообщений

**Что это.** Готовые маленькие диалоги: сообщение с кнопками и окно для
ввода одной строки.

**Аналоги:** `messageBox`, `inputBox`.

```rust
use tvision::*;

fn dialogs(app: &mut Program) {
    // Вопрос: функция возвращает команду нажатой кнопки.
    if message_box(app, "\x03Удалить файл?", mf::CONFIRMATION | mf::YES_BUTTON | mf::NO_BUTTON) == cm::YES {
        // …удалить…
    }
    // Сообщение побольше — своего размера.
    message_box_rect(app, Rect::new(0, 0, 60, 12), "Длинное сообщение\nв несколько строк", mf::ERROR | mf::OK_BUTTON, true);
    // Ввод строки: Some(текст) — нажали OK, None — отмена.
    if let Some(name) = input_box(app, "Новый файл", "~И~мя:", "без имени.txt", 100) {
        let _ = name;
    }
}
```

| Функция | Что делает |
|---------|-----------|
| `message_box(app, текст, флаги) -> команда` | сообщение 40×9 по центру |
| `message_box_rect(app, прямоугольник, текст, флаги, по_центру)` | сообщение своего размера |
| `input_box(app, заголовок, подпись, начальный_текст, макс_длина)` | строка ввода; `Some(текст)` или `None` |
| `build_message_box(прямоугольник, текст, флаги) -> Dialog` | собрать, не показывая (например, для `ctx.exec` из представления) |

**Флаги `mf`.** Заголовок: `INFORMATION` («Информация»), `WARNING`,
`ERROR`, `CONFIRMATION`. Кнопки: `OK_BUTTON`, `YES_BUTTON`, `NO_BUTTON`,
`CANCEL_BUTTON`; сочетания `YES_NO_CANCEL`, `OK_CANCEL`. Флаги
складываются знаком `|`. Первая кнопка — «по умолчанию» (Enter).

**Что важно знать.** Текст переносится по словам; `\n` — новая строка;
`\x03` в начале — по центру. Надписи кнопок и заголовков по-русски —
после `locale::set_language(Language::Ru)`; сами тексты хранятся в
`MsgBoxText`.
