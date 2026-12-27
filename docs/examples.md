# Примеры виджетов

Запускайте команды из корня репозитория. Достаточно Rust 1.90 или новее.
Новые примеры не требуют внешних крейтов, файлов, сети или SQLite и используют
общий терминальный API Windows/Linux. Рекомендуемый размер терминала — 80×25.

## Формы, данные и события

| Команда | Виджеты | Что попробовать и где прочитать результат |
|---|---|---|
| `cargo run --example input_controls` | `Combo`, `InputLong`, `MultiCheckBoxes`, `Memo` | ↓ открывает список сред; Enter выбирает. Лимит принимает `1–255` и `$1F`. Пробел меняет состояние права. Отредактируйте многострочный комментарий, нажмите «Применить»: появятся полученные значения. F2 повторно открывает форму с сохранёнными данными; Esc отменяет изменения |
| `cargo run --example time_fields` | `TimePicker`, `DurationEdit` | Измените часы/минуты/секунды клавишами или мышью: результат появится под полями. «Применить» читает `time()` и `duration()`, «Сбросить» возвращает последние применённые значения. Незавершённый ввод не заменяет сохранённые данные |
| `cargo run --example wizard` | `WizardDialog`, `Wizard`, валидаторы | Введите название, перейдите к параметрам (Alt+N или «Далее»), задайте число копий и флажок. Alt+B / «Назад» сохраняет поля. Пустое название блокирует переход, число вне диапазона — завершение. «Готово» читает поля с разных страниц; Esc не меняет модель |
| `cargo run --example lines_and_text` | `Line`, `ColoredText`, `StaticText`, `HBox`, `VBox` | Одинарные, двойные и вертикальные разделители, соединение с рамкой через `to_frame()`. Ctrl+F5, затем Shift+стрелки меняют размер; Enter завершает. Явный цвет берётся из текущей палитры при создании окна |
| `cargo run --example gallery` | `Rating`, `HexView` и другие виджеты | Ctrl+PgDn переключает вкладки. На «Графиках» поменяйте оценку: строка событий показывает `RATING_CHANGED`. На «Байты и текст» измените байт цифрами 0–9/A–F и нажмите «Прочитать»: выводятся начало буфера, признак правок и их позиции. На диск ничего не записывается |
| `cargo run --example new_widgets` | `Switch`, `SegmentedControl`, `Badge`, `SearchField`, `FilePickerField`, `ValidationSummary`, `Hyperlink`, `Timeline`, `Accordion` | Переключите автосохранение, выберите период, отправьте запрос Enter, выберите ошибку, активируйте ссылку или раскройте секцию. Последнее сообщение виджета отображается в строке событий; файловое поле открывает штатный `FileDialog` |
| `cargo run --example demo` | `Outline` и классические элементы | «Окна → Дерево каталогов»: Enter или двойной щелчок показывает имя выбранного узла и собранный путь |

Исходники: [input_controls](../examples/input_controls.rs),
[time_fields](../examples/time_fields.rs), [wizard](../examples/wizard.rs),
[lines_and_text](../examples/lines_and_text.rs), [gallery](../examples/gallery.rs),
[new_widgets](../examples/new_widgets.rs),
[demo](../examples/demo.rs).

В `input_controls` выбранная среда хранится в связанном `InputLine`.
Флаг `cbx::NO_TRANSFER` исключает из `Dialog::get_data()` сам список вариантов
`Combo`. Без этого флага список — отдельное значение `Value::List`, которое
нужно учитывать при заполнении и чтении всей формы. Многосостоянийные флажки
используют `cf::TWO_BITS`: два бита на элемент; 0 — наследовать, 1 — разрешить,
2 — запретить. Пробел циклически переключает состояния 0 → 2 → 1 → 0.

В мастере `of::VALIDATE` выставлен у страницы и её поля: проверка
`RELEASED_FOCUS` проходит по цепочке текущих групп. Код библиотеки не меняется.

Сообщения `TIME_CHANGED`, `DURATION_CHANGED` и `LIST_ITEM_SELECTED` приходят
соседям у владельца виджета. Примеры содержат небольшое представление,
которое получает их и вызывает `Ctx::post_command`, передавая управление
`AppHandler`. Программные установки времени сами сообщений не рассылают:
после сброса строка результата обновляется явно.

В `new_widgets` соседнее представление показывает сообщения `SWITCH_CHANGED`,
`SEGMENT_CHANGED`, `SEARCH_CHANGED`, `FILE_PICKER_CHANGED`,
`VALIDATION_SELECTED`, `HYPERLINK_ACTIVATED`, `TIMELINE_SELECTED` и
`ACCORDION_CHANGED`. `Badge` отображает состояние и не рассылает события.

`HexView` читается по команде через `data()`, `is_modified()` и `modified()`;
отдельного события изменения у него нет. Буфер остаётся массивом байтов,
поскольку после правки он не обязан содержать валидный UTF-8.
У линий и статического текста нет редактируемых данных и пользовательских
сообщений; показаны настройка, палитра и изменение компоновки.

## Пример bar_widgets

Запустите `cargo run --example bar_widgets`. F6 выбирает верхний счётчик, F7 — нижний.
Увеличьте значение стрелкой ↑, перейдите на Apply клавишей Tab и нажмите пробел.
Индикатор в той же панели покажет выбранное значение, а в нижней строке появится
надпись «Принято: …». Обработчик кнопки описан в [главе о меню](06-menus.md#однострочные-контейнеры).

Для проверки без интерактивного терминала выполните `cargo test --example bar_widgets`.
Тесты проверяют в том числе щелчок, отпускание кнопки за её пределами, ввод текста,
горячие клавиши и сужение окна.

## Покрытие остальных виджетов

Существующие примеры сохранены. Внутренние элементы составных виджетов
показаны через родительский компонент. Каждое имя ниже запускается как
`cargo run --example ИМЯ`, если не указано иначе.

| Виджеты / компоненты | Примеры | Основные сценарии |
|---|---|---|
| `Background`, `Desktop`, `Window`, `Dialog` | `learn_01_hello`…`learn_05_dialog`, `demo`, `app_settings` | Рабочий стол, открытие, фокус, закрытие, модальность |
| `MenuBar`, `StatusLine`, `BarWidgets` | `learn_02_menu`, `demo`, `bar_widgets` | Меню и горячие клавиши, индикатор, счётчик и кнопка в обеих панелях |
| `Button`, `Label`, `StaticText`, `InputLine` | `learn_05_dialog`, `learn_06_form`, `guide_contacts`, `gallery` | Начальные данные, проверка, результат; пароль и автодополнение |
| `Cluster`, `CheckBoxes`, `RadioButtons` | `learn_06_form`, `demo` | Битовые флаги, выбор одного варианта, обмен `Value` |
| `ListBox`, `ScrollBar` | `learn_06_form`, `demo` | Выбор, данные списка и прокрутка |
| `Table` | `table`, `table_proxy`, `json_table`, `table_cell_widgets` | Модель, правка, выделение, сортировка, фильтрация, составные ячейки, всплывающие редакторы, многострочные записи и панель подробностей (F4) |
| `TreeView` | `treeview`, `three_panes` | Ленивая загрузка, правка, поиск, флажки, получение выбранного узла |
| `TreeTable` | `tree_table` | Дерево с колонками, сортировка, правка |
| `PropertyGrid`, `Toolbar`, `SpinBox` | `propgrid` | Инспектор, команды, изменения и применение модели |
| `TabView`, `Splitter` | `tabs`, `splitter` | Переключение страниц, недоступная вкладка, изменение размеров частей |
| `DatePicker`, `Calendar`, `CalendarPopup` | `gallery` | Выбор даты, `DATE_CHANGED`, встроенный и выпадающий календарь |
| `Slider`, `Breadcrumbs` | `gallery` | Настройка, изменение значения, сообщения владельцу |
| `Sparkline`, `BarChart`, `Gauge`, `Spinner` | `gallery` | Данные графиков, таймер, пороги, завершение операции |
| `Switch`, `SegmentedControl`, `Badge`, `SearchField`, `FilePickerField`, `ValidationSummary`, `Hyperlink`, `Timeline`, `Accordion` | `new_widgets` | Изменение выбора, отправка поиска, выбор пути и ошибки, переход по событиям; обработчик сообщений |
| `ProgressBar` | `progress`, `json_load` | Виды полос, фоновые операции, отмена |
| `Editor`, `EditWindow`, `FileEditor`, `Indicator` | `tvedit`, `editor_syntax`, `unicode` | Загрузка, редактирование, сохранение, подсветка, диагностика и графемы |
| `MarkdownViewer`, `DiffView` | `markdown`, `gallery` | Просмотр, прокрутка, переход по различиям |
| `LogView` | `log_view`, `event_proxy` | Фильтрация, поиск, пауза, автопрокрутка, сообщения фонового потока |
| `Terminal`, `InteractiveTerminal` | `splitter`, `lfm`, `interactive_terminal` | Вывод, прокрутка, оболочка через PTY/ConPTY |
| `CommandPalette` | `command_palette` | Команды из меню, нечёткий поиск, выполнение |
| `History`, `HistoryWindow` | `lfm` | История командной строки, выбор предыдущего ввода |
| `FileDialog`, `FileList`, `FileInfoPane` | `tvedit`, `demo` | Выбор файла, открытие и сохранение |
| `ChDirDialog`, `DirListBox`, `DriveDialog` | `tvedit`, `lfm`, `tvdemo` | Смена каталога, корни и диски, с учётом платформы |
| `DualPanel`, `FilePanel` | `lfm` | Выделение, вкладки, файловые операции, состояние панелей |
| `HelpWindow`, `HelpViewer` | `demo`, `tvdemo`, `tvhc` | Контекстная справка, переходы, подготовка справочного файла |
| `ColorDialog`, `ColorSelector`, `ColorDisplay`, `Color256Dialog`, `Color256Selector` | `colors`, `demo`, `tvdemo` | Выбор цветов и применение палитры; вложенные селекторы через диалог |
| `MonoColorDialog`, `MonoColorSelector` | `propgrid`, `gallery` | Выбор монохромного атрибута и получение результата |
| `ComboWindow` | `input_controls` через `Combo` | Автоматическое открытие popup; конструктор окна не входит в публичный API |
| `Toast`, `Tooltip` | `gallery` | Важность уведомлений, длительность и контекстные подсказки |
| `Frame`, `Scroller` | Окна примеров, `tvdemo` | Рамки окон, собственный прокручиваемый просмотрщик файлов |
| `HBox`, `VBox`, `Grid`, `Form` | `layout_demo`, `lines_and_text`, `time_fields` | Компоновка, растяжение, изменение размеров |

SQLite-примеры требуют системную SQLite и признак `sqlite`:
`cargo run --example sqlite_query --features sqlite`, аналогично
`sql_contacts` и `sql_console`.

Сгенерированные формы TVCreator остаются дополнительной демонстрацией:
`cargo run -p tvcreator --example generated_forms`. Они не заменяют примеры
обработки событий и получения данных выше.

## Самостоятельные приложения

[Клиент загрузки торрентов — инструкция запуска](../examples/torrent-client/README.md#запуск).
Пример показывает таблицу загрузок, журнал и диалоги и собирается отдельно от основного workspace.

## Проверки

```text
cargo test --example input_controls --example wizard --example lines_and_text
cargo test --example time_fields --example gallery --example demo
cargo test --example new_widgets
cargo test --workspace --all-targets
cargo test --all-targets --features sqlite
cargo fmt --all -- --check
cargo clippy --all-targets --workspace --features sqlite -- -D warnings
cargo +1.90.0 check --workspace --all-targets --features sqlite
```

Тесты используют `HeadlessBackend`: клавиатуру и двойной щелчок, обмен данными,
отмену, проверку страниц мастера, границы длительности, чтение правок HexView,
видимость оценки на экране 80×25 и перерасчёт разделителей при изменении размера.
