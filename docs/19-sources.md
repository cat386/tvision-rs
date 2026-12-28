# 19. Справочник по исходникам

Эта глава — карта исходного кода библиотеки: что лежит в каждом файле
`src/`, какие в нём главные типы, от чего он зависит и где его тесты. Она
нужна тем, кто правит саму библиотеку или ищет, как устроен тот или иной
элемент. Описание API для программ — в `cargo doc --open` и в
[руководстве](guide/README.md).

Номера строк не приводятся: они быстро устаревают. Размеры файлов даны
примерно, чтобы было видно, где много кода.

## Как устроен код

Библиотека собрана слоями; каждый слой пользуется только нижними:

```text
  mvc, sql                    готовые каркасы: таблица записей, базы данных
  widgets/*                   окна, диалоги, списки, редактор, таблица, дерево…
  program, group, view        дерево представлений, цикл событий, Ctx, отрисовка
  event, drawbuf, color,      события, ячейки экрана, цвета и палитры,
  text, geometry, layout      ширина символов, Rect/Point, раскладки
  platform/*                  терминал: Unix, Windows, «невидимый» для тестов
```

Внешних зависимостей нет. Всё, что обычно берут из crates.io (JSON,
время, буфер обмена, обёртка SQLite), написано здесь же.

Крупные виджеты разбиты на каталоги с файлами по темам. Снаружи это не
видно: `mod.rs` каталога реэкспортирует всё публичное, и пути вида
`tvision::widgets::table::DEFAULT_TABLE_COLORS` или
`tvision::widgets::editor::MAX_UNDO` те же, что были у одного файла.
Внутри каталога части видят друг друга через `pub(super)`.

## Корень: `src/`

| Файл | Строк | Что внутри | Главные типы |
|------|------:|------------|--------------|
| `lib.rs` | 100 | объявление модулей и реэкспорт всего нужного программе (`use tvision::*;`) | — |
| `geometry.rs` | 110 | точка и прямоугольник, пересечение, объединение, сдвиг | `Point`, `Rect` |
| `event.rs` | 430 | события клавиатуры и мыши, команды и сообщения; коды команд `cm` | `Event`, `Key`, `KeyEvent`, `Mods`, `MouseEvent`, `Message`, `Info` |
| `event_proxy.rs` | 35 | ограниченная очередь фоновых событий и пробуждение UI | `EventProxy` |
| `text/grapheme.rs`, `text/grapheme_data.rs` | 1450 | сегментация Unicode-графем и генерируемые таблицы UAX #29; генератор — `tools/unicode/` | функции `graphemes`, `grapheme_ranges`, границы графем |
| `text.rs` | 600 | ширина символов на экране (Unicode, широкие символы), C-строки с `~горячими~` буквами, перенос по словам, перепутанная раскладка; внутренние поля фиксированной ширины `fit_width`, `center_width`, `fit_path_left` | функции `str_width`, `char_width`, `hotkey`, `swap_layout`, `wrap_text` |
| `drawbuf.rs` | 220 | ячейка экрана, буфер строки для отрисовки, экранный буфер | `Cell`, `DrawBuffer`, `ScreenBuffer` |
| `color.rs`, `color/rgb.rs` | 1030 | атрибуты BIOS, xterm-256 и TrueColor, откат при выводе, палитры | `ColorMode`, функции `attr`, `attr256`, `rgb`, `shade_bg`; модуль `palettes` |
| `boxdraw.rs` | 250 | символы рамок и соединение линий (`┼`, `├`…) | `Segment`, `Joints` |
| `view/` | 1300 | трейт `View`, флаги, макросы `impl_view_basics!` и др. (`mod.rs`); состояние `ViewState` и данные `Value` (`state.rs`); контекст событий `Ctx`, запросы, команды, таймеры (`ctx.rs`); контекст отрисовки `DrawCtx` (`draw.rs`) | `View`, `ViewState`, `Ctx`, `DrawCtx`, `Value`, `CommandSet` |
| `group.rs` | 830 | группа представлений: дети, фокус, порядок Tab, раздача событий по фазам, обмен данными | `Group` |
| `program/` | 1130 | программа: рабочий стол, меню и строка состояния, цикл событий, модальные окна, таймеры, уведомления. `mod.rs` — `Program`, создание и доступ к частям; `run.rs` — главный цикл и `exec_view`; `input.rs` — получение событий, таймеры, мышь; `dispatch.rs` — доставка событий, модальный режим, запросы, меню; `notify.rs` — уведомления и подсказки; `draw.rs` — отрисовка | `Program`, `AppHandler`, `NoHandler` |
| `layout/` | 1280 | раскладки в духе Qt: ряды, столбцы, сетка, форма, растяжки, политики размера. `policy.rs` — политики, выравнивание, поля; `item.rs` — элемент и распорка; `axis.rs` — раздача места по оси; `build.rs` — построители и публичные методы; `place.rs` — измерение и расстановка | `HBox`, `VBox`, `Grid`, `Form`, `SizePolicy`, `Layout` |
| `locale.rs` | 180 | язык встроенных надписей (английский, русский), `tr` | `Language` |
| `theme.rs` | 660 | темы: палитра приложения в файле `.tvtheme` | `Theme`, `Base`, `Color` |
| `settings/` | 1200 | настройки программы: типы и прежние реэкспорты (`mod.rs`), файл и JSON (`storage.rs`), применение и размещение окон (`apply.rs`), диалог и предпросмотр (`dialog.rs`), тесты (`tests.rs`) | `Settings`, `WindowPlace` |
| `json.rs` | 590 | разбор и запись JSON | `Json`, `JsonError` |
| `fileops.rs` | 810 | копирование, перенос, удаление файлов в фоне с прогрессом и вопросами о конфликтах | `FileJob`, `JobKind`, `JobProgress`, `Conflict` |
| `svg.rs` | 300 | снимок экрана в SVG (для документации) | методы `ScreenBuffer::to_svg`, `crop` |
| `fuzz.rs` | 190 | только тесты: случайный ввод в разборщики терминала | — |
| `sqlite.rs` | 550 | (`--features sqlite`) обёртка над системной `libsqlite3` | `Connection`, `Rows`, `SqlValue` |
| `pty/` | 750 | запуск сессии, очереди и порядок закрытия (`mod.rs`), циклы чтения/записи/наблюдения (`workers.rs`), PTY Linux (`linux.rs`), ConPTY Windows (`windows.rs`), отказ на остальных ОС (`unsupported.rs`) | `PtySession`, `PtyEvent` |
| `vt/` | 820 | чистая модель экрана (`screen.rs`), потоковый VT-парсер (`parser.rs`), клавиши (`keys.rs`), общие ограничения размеров экрана и сессии (`size.rs`) | `TerminalScreen`, `encode_key` |

## Платформа: `src/platform/`

| Файл | Строк | Что внутри | Главные типы |
|------|------:|------------|--------------|
| `mod.rs` | 240 | трейт терминала и «сырые» события; «невидимый» терминал для тестов | `Backend`, `RawEvent`, `HeadlessBackend` |
| `ansi.rs` | 460 | вывод экрана ANSI-последовательностями, разбор клавиш и мыши из потока байтов | `AnsiWriter`, `InputParser` |
| `unix.rs` | 340 | терминал Unix: termios, сигналы, размер окна | `UnixBackend` |
| `windows.rs` | 430 | консоль Windows 10+ | `WindowsBackend` |
| `script.rs` | 350 | терминал по сценарию: клавиши из списка, снимки экрана в файлы | `ScriptBackend`, `Step` |
| `clipboard.rs` | 370 | буфер обмена: внутренний и системный (OSC 52, Windows) | `Clipboard`, `ClipboardBackend` |
| `time.rs` | 180 | местное время без внешних библиотек | `DateTime` |
| `wake.rs` | 160 | socket pair Unix и kernel event Windows для пробуждения UI | внутренний `WakeSignal` |

## Виджеты: `src/widgets/`

`mod.rs` объявляет модули и реэкспортирует их типы. Ниже — по группам.

### Окна и каркас

| Файл | Что внутри | Главные типы |
|------|------------|--------------|
| `window.rs` | окно: рамка, заголовок, номер, полосы прокрутки, раскладка | `Window` |
| `frame.rs` | рамка окна, кнопки закрытия и разворота | `Frame` |
| `dialog.rs` | диалоговое окно | `Dialog` |
| `desktop.rs` | рабочий стол, переключение и расстановка окон | `Desktop` |
| `background.rs` | фон рабочего стола | `Background` |
| `menu.rs` | меню, строка меню, всплывающее меню | `Menu`, `MenuItem`, `MenuBar` |
| `statusline.rs` | строка состояния | `StatusLine`, `StatusDef`, `StatusItem` |
| `msgbox.rs` | окна сообщений и ввода строки | функции `message_box`, `input_box` |
| `splitter.rs` | перетаскиваемый разделитель двух частей окна | `Splitter` |
| `tabview.rs` | вкладки | `TabView` |
| `toast.rs` | всплывающие уведомления и подсказки | `Toast`, `Tooltip` |
| `bar_widgets.rs` | однострочный контейнер виджетов в меню и строке состояния | `BarWidgets`, `BarAlignment` |
| `toolbar.rs` | панель команд в одну строку | `Toolbar`, `ToolbarItem` |
| `wizard.rs` | мастер по шагам | `Wizard`, `WizardDialog` |

### Элементы управления

| Файл | Что внутри | Главные типы |
|------|------------|--------------|
| `button.rs` | кнопка | `Button` |
| `statictext.rs` | текст и метка | `StaticText`, `Label` |
| `inputline.rs` | строка ввода, автодополнение | `InputLine`, `Completer` |
| `inputlong.rs` | ввод целого числа | `InputLong` |
| `validate.rs` | проверка ввода: маски, фильтры, диапазоны | `Validator`, `PictureValidator`, `RangeValidator`… |
| `cluster.rs` | флажки и переключатели | `Cluster` |
| `combo.rs` | выпадающий список у строки ввода | `Combo`, `ComboWindow` |
| `history.rs` | история ввода у строки | `History` |
| `datepicker.rs` | даты и календарь | `Date`, `Calendar`, `DatePicker` |
| `timepicker.rs` | время суток, длительность и проверка диапазона | `TimeOfDay`, `TimePicker`, `DurationEdit` |
| `slider.rs` | ползунок | `Slider` |
| `spinbox.rs` | счётчик ▲/▼ | `SpinBox` |
| `switch.rs` | двухпозиционный переключатель | `Switch` |
| `segmented.rs` | выбор одного сегмента из ряда | `SegmentedControl`, `Segment` |
| `search.rs` | строка поиска с подсказкой | `SearchField` |
| `filepicker.rs` | путь и кнопка `FileDialog` | `FilePickerField` |
| `hyperlink.rs` | ссылка без открытия браузера | `Hyperlink` |
| `progress.rs` | полоса выполнения | `ProgressBar` |
| `gauge.rs` | индикатор уровня с порогами | `Gauge` |
| `rating.rs` | оценка звёздами | `Rating` |
| `badge.rs` | компактный статус | `Badge`, `BadgeTone` |
| `spinner.rs` | индикатор занятости | `Spinner` |
| `line.rs` | горизонтальная или вертикальная черта | `Line` |
| `breadcrumbs.rs` | «хлебные крошки» | `Breadcrumbs` |
| `chart.rs` | графики из символов | `Sparkline`, `BarChart` |
| `scrollbar.rs` | полоса прокрутки (сообщения `SCROLL_BAR_*`) | `ScrollBar` |

### Просмотр данных

| Файл или каталог | Что внутри | Главные типы |
|------------------|------------|--------------|
| `listbox.rs` | список в один или несколько столбцов | `ListBox` |
| `outline.rs` | дерево из оригинала (`TOutline`) | `Outline`, `Node` |
| `treeview/` | современное дерево (см. ниже) | `TreeView`, `TreeNode` |
| `table/` | таблица (см. ниже) | `Table`, `TableModel` |
| `scroller.rs` | прокручиваемая область и текстовый терминал | `Scroller`, `Terminal` |
| `interactive_terminal.rs` | живой процесс PTY/ConPTY, клавиатура, мышь и прокрутка истории; отдельный компонент от Terminal-журнала | `InteractiveTerminal` |
| `hexview.rs` | шестнадцатеричный просмотр и правка | `HexView` |
| `diffview.rs` | сравнение двух текстов | `DiffView` |
| `propgrid.rs` | сетка «имя — значение» | `PropertyGrid`, `Property`, `PropKind` |
| `timeline.rs` | ограниченная лента событий | `Timeline`, `TimelineEntry` |
| `accordion.rs` | раскрываемые секции | `Accordion`, `AccordionSection` |
| `validation.rs` | сводка ошибок валидации | `ValidationSummary` |
| `markdown.rs` | просмотр простого Markdown | `MarkdownViewer` |
| `help.rs` | справка: файл, темы, ссылки, окно | `HelpFile`, `HelpViewer`, `HelpWindow` |
| `cmdpalette.rs` | палитра команд с нечётким поиском | `CommandPalette` |

### Файлы и цвета

| Файл или каталог | Что внутри | Главные типы |
|------------------|------------|--------------|
| `filedlg/` | диалоги «Открыть», «Сохранить», смены каталога и диска (см. ниже) | `FileDialog`, `ChDirDialog`, `DriveDialog` |
| `filepanel/` | файловые панели в духе lfm (см. ниже) | `FilePanel`, `DualPanel` |
| `colorsel.rs` | диалоги цветов (16 и 256) | `ColorDialog`, `Color256Dialog` |
| `monosel.rs` | выбор монохромного атрибута | `MonoColorSelector`, `MonoColorDialog` |
| `editor/` | текстовый редактор (см. ниже) | `Editor`, `FileEditor`, `EditWindow` |

### Внутренние помощники

Эти модули не видны программам (`pub(crate)`); ими пользуются виджеты.

| Файл | Что внутри | Кто пользуется |
|------|------------|----------------|
| `scrolling.rs` | `keep_visible` — держать строку курсора в окне; `changed` — сообщать полосам прокрутки только новое; `set_scroll_bar`, `is_own_bar` | `ListBox`, `TreeView`, `Table`, `Outline`, `HexView`, `CommandPalette`, `Editor`, `Scroller`, `FilePanel` |
| `listnav.rs` | клавиши ↑ ↓ PgUp PgDn Home End: разбор (`ListKeys`) и новая строка (`ListMove`); в начале файла — таблица различий между элементами | `ListBox`, `TreeView`, `Table`, `Outline`, `CommandPalette`, `FilePanel` |
| `typeahead.rs` | поиск по буквам: строка поиска с таймаутом (`TypeAhead`) и поиск по кругу (`find_cyclic`); таблица различий | `TreeView`, `FileDialog`, `FilePanel` |

Поля фиксированной ширины (`fit_width` и др.) лежат в `src/text.rs`.

### Редактор: `src/widgets/editor/`

Один тип `Editor` описан в нескольких файлах — каждый файл добавляет
свой блок `impl Editor`.

| Файл | Что внутри |
|------|------------|
| `mod.rs` | описание модуля и реэкспорт |
| `buffer.rs` | флаги поиска `ef`, позиция `Pos`, журнал правок, структура `Editor`, создание, доступ к тексту |
| `edit.rs` | вставка и удаление, правка с журналом отмены, отмена и возврат |
| `motion.rs` | экранные столбцы (табуляция), движение курсора, слова, прокрутка за курсором |
| `commands.rs` | поиск и замена, выполнение команд, коды команд `ec` |
| `keys.rs` | таблицы клавиш WordStar, обработка событий, связь с полосами и индикатором |
| `view.rs` | отрисовка, `impl View for Editor` |
| `memo.rs` | `Memo` — поле для диалогов |
| `file.rs` | `FileEditor`: загрузка, сохранение, переводы строк, резервные копии, `MAX_UNDO`, `absolute` |
| `window.rs` | `Indicator` и `EditWindow` |
| `dialogs.rs` | диалоги поиска и замены |
| `syntax.rs` | подсветка: интервалы, цвета, трейт подсветки |
| `rust_syntax.rs` | подсветка Rust и диагностика |
| `tests.rs` | модульные тесты |

### Таблица: `src/widgets/table/`

| Файл | Что внутри |
|------|------------|
| `mod.rs` | описание (клавиши, мышь, сообщения) и реэкспорт |
| `model.rs` | трейт `TableModel`, `VecTableModel`, `FnTableModel`, `column_letters`, `natural_cmp` |
| `proxy.rs` | `SortFilterModel`: фильтрация, сортировка, соответствие строк источнику, общий revision |
| `tree.rs`, `tree_model.rs` | `TreeTable`, `TreeTableNode`: дерево с колонками, раскрытие и сортировка соседних узлов |
| `log.rs` | `LogView`, `LogLevel`, `LogEntry`: ограниченный структурированный журнал |
| `column.rs` | `Align`, `TableColumn`, `SelectionMode`, `TableColors`, `DEFAULT_TABLE_COLORS` |
| `grid.rs` | структура `Table`: настройка цепочкой, методы для программы, геометрия столбцов |
| `draw.rs` | цвета по палитре владельца и отрисовка |
| `edit.rs` | правка ячейки на месте, фабрики редакторов |
| `popup.rs` | всплывающие редакторы ячеек (`PopupEditor`) |
| `details.rs` | панель подробностей записи (F4) |
| `events.rs` | мышь, колесо, клавиши, сообщения полос, движение курсора |
| `view.rs` | `impl View for Table`: раздача событий по частям из `events.rs` |
| `tests.rs` | модульные тесты |

### Дерево: `src/widgets/treeview/`

| Файл | Что внутри |
|------|------------|
| `mod.rs` | описание и реэкспорт |
| `node.rs` | `TreeNode`, `TreePath`, `TreeLoader`, `CheckState` |
| `style.rs` | `TreeGlyphs`, `TreeColors`, `DEFAULT_TREE_COLORS` |
| `tree.rs` | структура `TreeView` и все методы для программы: узлы, курсор, раскрытие, флажки, правка |
| `rows.rs` | видимые строки, прокрутка, отрисовка строки, попадание мыши, быстрый поиск, связь с полосами |
| `events.rs` | мышь, колесо, клавиши, сообщения полос |
| `view.rs` | `impl View for TreeView` |
| `tests.rs` | модульные тесты |

### Файловая панель: `src/widgets/filepanel/`

| Файл | Что внутри |
|------|------------|
| `mod.rs` | описание (возможности, клавиши) и реэкспорт |
| `entry.rs` | `FileKind`, `FileClass`, `PanelEntry`, `SortMode`, классы файлов по расширениям |
| `filter.rs` | `glob_match`, `FileFilter` |
| `format.rs` | размеры и даты для показа, `available_roots` |
| `colors.rs` | `FilePanelColors` |
| `panel.rs` | `FilePanel`: вкладки, история, выделение, сортировка, чтение каталогов, `HISTORY_LIMIT` |
| `view.rs` | отрисовка, события, режим поиска Ctrl+S, строка сведений |
| `dual.rs` | `DualPanel` |
| `tests.rs` | модульные тесты |

### Файловые диалоги: `src/widgets/filedlg/`

| Файл | Что внутри |
|------|------------|
| `mod.rs` | описание, флаги `fd`, тексты `FileDialogText`, реэкспорт |
| `entries.rs` | `wild_match`, `is_wild`, `FileEntry`, `read_directory`, `civil_time` |
| `list.rs` | `FileList` |
| `info.rs` | `FileInfoPane` |
| `dialog.rs` | `FileDialog`, `normalize` |
| `chdir.rs` | `DirListBox`, `ChDirDialog`, флаги `cd` |
| `drive.rs` | `DriveDialog`, `root_of`, `current_drive` |
| `tests.rs` | модульные тесты |

## Данные: `src/mvc/` и `src/sql/`

| Файл | Что внутри | Главные типы |
|------|------------|--------------|
| `mvc/mod.rs` | каркас «таблица записей + диалог правки» | — |
| `mvc/data.rs` | значения, поля, схема, запись | `Data`, `Field`, `Schema`, `Record` |
| `mvc/model.rs` | записи в памяти и хранилище | `Model` |
| `mvc/storage.rs` | хранилища: память, JSON, SQLite; `open_storage` | `Storage`, `MemoryStorage`, `JsonStorage` |
| `mvc/view.rs` | таблица над моделью, окно, диалог записи | `ModelTableModel`, `ModelWindow` |
| `mvc/controller.rs` | команды «Добавить», «Изменить», «Удалить» | `CrudController` |
| `mvc/tests.rs` | тесты каркаса | — |
| `sql/mod.rs` | (`--features sqlite`) слой баз данных по образцу Qt SQL | — |
| `sql/database.rs` | соединение, запрос, транзакция | `Database`, `Query`, `Transaction` |
| `sql/driver.rs` | контракт драйвера СУБД | `Driver`, `Conn`, `ConnectOptions` |
| `sql/sqlite.rs` | драйвер SQLite | `SqliteDriver` |
| `sql/params.rs` | параметры `?`, `:имя`, `@имя`, `$имя` в тексте SQL | — |
| `sql/value.rs` | значения, строки, результаты | `SqlValue`, `Row`, `ResultSet` |
| `sql/error.rs` | ошибки | `SqlError`, `ErrorKind` |
| `sql/job.rs` | долгий запрос в фоновом потоке | `QueryJob` |
| `sql/query_model.rs` | результат запроса для `Table` | `SqlQueryModel` |
| `sql/table_model.rs` | таблица базы для `Table` с правкой | `SqlTableModel`, `EditStrategy` |

## Тесты

Модульные тесты лежат рядом с кодом (`#[cfg(test)] mod tests` или
`tests.rs` в каталоге модуля). Интеграционные — в `tests/`; почти все
запускают программу на «невидимом» терминале `HeadlessBackend` и читают
экран.

| Файл | Что проверяет |
|------|---------------|
| `tests/headless.rs` | программа целиком: окна, меню, диалоги, фокус, данные |
| `tests/snapshots.rs` | снимки экрана (текст и цвет каждой ячейки) для `ListBox`, `Table`, `TreeView`, `Outline`, `HexView`, `CommandPalette`, `Editor`, `FilePanel` после набора клавиш; эталоны — в `tests/snapshots/`, пересоздать: `UPDATE_SNAPSHOTS=1 cargo test --test snapshots` |
| `tests/table.rs` | таблица: клавиши, мышь, правка, сортировка, ширина столбцов |
| `tests/editor.rs` | редактор и файловые диалоги |
| `tests/filepanel.rs` | файловая панель и две панели |
| `tests/stage3.rs` | дерево, диалог цветов, справка |
| `tests/overlay.rs` | таймеры, уведомления, подсказки |
| `tests/colors256.rs` | 256 цветов: палитра, диалог, вывод |
| `tests/sql_contract.rs` | (`--features sqlite`) контракт драйвера СУБД |
| `tests/sql_models.rs` | (`--features sqlite`) модели SQL для таблицы |

Примеры кода из руководства (`docs/guide`) проверяются как doctest'ы:
сначала `cargo build --features sqlite --lib`, затем для каждой главы

```text
rustdoc --edition 2021 --test docs/guide/<глава>.md     --extern tvision=target/debug/libtvision.rlib -L target/debug/deps
```

Как писать свои тесты на «невидимом» терминале — в главе
[Тестирование](14-testing.md).

## Рядом с `src/`

* `examples/` — примеры: `learn_*` к урокам руководства, `demo`,
  `gallery`, `new_widgets`, `lfm` (файловый менеджер), `tvedit` (редактор), `table`,
  `treeview`, `mvc_*`, `sql_*` и др. Запуск: `cargo run --example имя`.
* `tools/tvcreator` — дизайнер форм (`.tvui`), отдельный крейт рабочего
  пространства.
* `tools/tvtheme` — редактор тем (`.tvtheme`).
* `tools/guide-pdf` — сборка руководства в PDF.

## Куда смотреть, если…

| Нужно… | Файлы |
|--------|-------|
| понять, как событие доходит до элемента | `program/` (`run.rs`, `input.rs`, `dispatch.rs`), `group.rs` (фазы и фокус), `view/ctx.rs` (`Ctx`) |
| добавить свой виджет | `view/mod.rs` (трейт `View`), любой простой пример: `widgets/button.rs`, `widgets/slider.rs` |
| поменять цвета элемента | `color.rs` (`palettes`), функция `palette` элемента |
| поправить прокрутку или клавиши списка | `widgets/scrolling.rs`, `widgets/listnav.rs`, затем сам элемент |
| поправить поиск по буквам | `widgets/typeahead.rs` |
| разобраться с вводом в терминале | `platform/ansi.rs`, `platform/unix.rs`, `platform/windows.rs` |
| проверить, что вид элемента не изменился | `tests/snapshots.rs` |
