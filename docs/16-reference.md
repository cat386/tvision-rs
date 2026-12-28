# 16. Справочник констант

Все модули доступны после `use tvision::*;` (`cm::OK`, `bf::DEFAULT`…).

## `cm` — команды

Номера совпадают с оригиналом. Команды 0–255 можно запрещать
(`disable_command`), команды больше 255 — нет. Свои команды нумеруйте
от 100 до 255 или от 1000 и выше (кроме занятых ниже).

### Общие и окон

В скобках — клавиши, которые обычно назначают этим командам в строке
состояния или меню (сами по себе они к командам не привязаны).

| Константа | № | Смысл |
|-----------|---|-------|
| `VALID` | 0 | проверка «готово к работе» (`valid(cm::VALID)` при вставке окна) |
| `QUIT` | 1 | выход из программы |
| `ERROR` | 2 | ошибка |
| `MENU` | 3 | открыть меню (обычно F10) |
| `CLOSE` | 4 | закрыть окно (Alt+F3) |
| `ZOOM` | 5 | распахнуть / восстановить (F5) |
| `RESIZE` | 6 | двигать / менять размер с клавиатуры (Ctrl+F5) |
| `NEXT` | 7 | следующее окно (F6) |
| `PREV` | 8 | предыдущее окно (Shift+F6) |
| `HELP` | 9 | справка (F1) |

### Диалоги

| Константа | № | Смысл |
|-----------|---|-------|
| `OK` | 10 | OK — завершает модальный диалог |
| `CANCEL` | 11 | Отмена — завершает модальный диалог (Esc) |
| `YES` | 12 | Да — завершает модальный диалог |
| `NO` | 13 | Нет — завершает модальный диалог |
| `DEFAULT` | 14 | сообщение: нажать кнопку по умолчанию (Enter) |

### Приложение

| Константа | № | | Константа | № |
|-----------|---|-|-----------|---|
| `CUT` | 20 | | `NEW` | 30 |
| `COPY` | 21 | | `OPEN` | 31 |
| `PASTE` | 22 | | `SAVE` | 32 |
| `UNDO` | 23 | | `SAVE_AS` | 33 |
| `CLEAR` | 24 | | `SAVE_ALL` | 34 |
| `TILE` | 25 | | `CH_DIR` | 35 |
| `CASCADE` | 26 | | `DOS_SHELL` | 36 |
| `REDO` | 27 | | `CLOSE_ALL` | 37 |

`TILE` и `CASCADE` обрабатывает рабочий стол; `CUT`…`REDO`, `SAVE`,
`SAVE_AS` — редактор в фокусе; остальные — ваша программа.

`COMMAND_PALETTE` (1011) открывает палитру команд (`CommandPalette`):
её обрабатывает сама программа, если обработчик приложения не вызвал
`ev.clear()`.

### Широковещательные сообщения

| Константа | № | Данные |
|-----------|---|--------|
| `RECEIVED_FOCUS` | 50 | `Info::Id` получившего фокус |
| `RELEASED_FOCUS` | 51 | `Info::Id` потерявшего фокус |
| `COMMAND_SET_CHANGED` | 52 | — |
| `SCROLL_BAR_CHANGED` | 53 | `Info::Scroll` |
| `SCROLL_BAR_CLICKED` | 54 | `Info::Id` полосы |
| `SELECT_WINDOW_NUM` | 55 | `Info::Int` номер окна |
| `LIST_ITEM_SELECTED` | 56 | `Info::Id` списка, дерева или таблицы |
| `TABLE_CURSOR_MOVED` | 57 | `Info::Id` таблицы |
| `TABLE_CELL_EDITED` | 58 | `Info::Id` таблицы |
| `FILE_PANEL_DIR_CHANGED` | 63 | `Info::Id` файловой панели |
| `TREE_CURSOR_MOVED` | 64 | `Info::Id` дерева `TreeView` |
| `TREE_NODE_TOGGLED` | 65 | `Info::Id` дерева: узел раскрыт или свёрнут |
| `TREE_CHECK_CHANGED` | 66 | `Info::Id` дерева: изменились флажки |
| `TAB_CHANGED` | 67 | `Info::Text { id, text }`: id вкладок `TabView` и заголовок новой вкладки |
| `SPLITTER_MOVED` | 68 | `Info::Id` разделителя `Splitter` (получают его соседи) |
| `TIMER` | 69 | `Info::Int` — номер таймера (`TimerId`); получает только запустившее его представление |
| `SLIDER_CHANGED` | 70 | `Info::Progress { id, value }`: id ползунка `Slider` и новое значение |
| `BREADCRUMB_SELECTED` | 71 | `Info::Progress { id, value }`: id крошек `Breadcrumbs` и номер сегмента |
| `DATE_CHANGED` | 72 | `Info::Text { id, text }`: id `Calendar` / `DatePicker` и дата `ГГГГ-ММ-ДД` |
| `TIME_CHANGED` | 73 | `Info::Text { id, text }`: id `TimePicker` и время `ЧЧ:ММ:СС` |
| `DURATION_CHANGED` | 74 | `Info::Text { id, text }`: id `DurationEdit` и длительность `ЧЧ:ММ:СС` |
| `TERMINAL_OUTPUT` | 75 | `Info::Id` терминального виджета: в сессии PTY/ConPTY есть данные |
| `MONO_COLOR_CHANGED` | 76 | `Info::Progress { id, value }`: id `MonoColorSelector` и байт атрибута 0–255 |
| `WIZARD_PAGE_CHANGED` | 77 | `Info::Progress { id, value }`: id мастера и номер страницы с 0 |
| `WIZARD_FINISHED` | 78 | `Info::Id` мастера: нажата кнопка «Готово» |
| `PROPGRID_VALUE_CHANGED` | 79 | `Info::Text { id, text }`: id сетки и имя изменённого свойства |
| `PROPGRID_ACTIVATED` | 80 | `Info::Text { id, text }`: id сетки и имя свойства (F2 или двойной щелчок) |
| `SPINBOX_CHANGED` | 81 | `Info::Progress { id, value }`: id счётчика и новое значение |
| `RATING_CHANGED` | 85 | `Info::Progress { id, value }`: id `Rating` и оценка |
| `SWITCH_CHANGED` | 86 | `Info::Progress { id, value }`: 1 — включено, 0 — выключено |
| `SEGMENT_CHANGED` | 87 | `Info::Progress { id, value }`: номер сегмента с 0 |
| `SEARCH_CHANGED` | 88 | `Info::Text { id, text }`: запрос `SearchField` (Enter, Esc, Ctrl+L) |
| `FILE_PICKER_CHANGED` | 89 | `Info::Text { id, text }`: путь после выбора в `FileDialog` |
| `VALIDATION_SELECTED` | 90 | `Info::Progress { id, value }`: номер ошибки в `ValidationSummary` |
| `HYPERLINK_ACTIVATED` | 91 | `Info::Text { id, text }`: URL ссылки |
| `TIMELINE_SELECTED` | 92 | `Info::Progress { id, value }`: номер записи ленты |
| `ACCORDION_CHANGED` | 93 | `Info::Progress { id, value }`: номер секции аккордеона |
| `RECORD_HISTORY` | 60 | — или `Info::Id` строки ввода |
| `GRAB_DEFAULT` | 61 | — |
| `RELEASE_DEFAULT` | 62 | — |

### Редактор и файловые диалоги

| Константа | № | | Константа | № |
|-----------|---|-|-----------|---|
| `FIND` | 82 | | `FILE_OPEN` | 1001 |
| `REPLACE` | 83 | | `FILE_REPLACE` | 1002 |
| `SEARCH_AGAIN` | 84 | | `FILE_CLEAR` | 1003 |
| `UPDATE_TITLE` | 523 | | `FILE_INIT` | 1004 |
| `SELECT_ALL` | 524 | | `CHANGE_DIR` | 1005 |
| `FILE_FOCUSED` | 102 | | `REVERT` | 1006 |
| `FILE_DOUBLE_CLICKED` | 103 | | `FILE_PANEL_EXECUTE` | 1010 |

Внутренние сообщения библиотеки (не используйте эти номера):
`SCROLL_BAR_SET` (`0xFF10`), `HISTORY_SET` (`0xFF11`), `INDICATOR_SET` (`0xFF12`), `PROGRESS_SET` (`0xFF13`);
кнопки «256…» диалога цветов — `0xFF20`, `0xFF21`.
Внутренние команды редактора `editor::ec::*` занимают 500–525.

## `kb` — клавиши

Конструкторы: `key(Key)`, `alt(char)`, `ctrl(char)`, `f(n)`, `alt_f(n)`,
`ctrl_f(n)`, `shift_f(n)`.

Константы: `ENTER`, `ESC`, `TAB`, `SHIFT_TAB`, `F1`, `F2`, `F3`, `F5`,
`F6`, `F10`, `ALT_X`, `ALT_F3`, `CTRL_F5`, `SHIFT_F6`.

Кнопки мыши (`event::`): `MB_LEFT` = 1, `MB_RIGHT` = 2, `MB_MIDDLE` = 4.

## `sf` — состояние (`ViewState::state`)

| Константа | Значение | Смысл |
|-----------|----------|-------|
| `VISIBLE` | `0x001` | видимо |
| `CURSOR_VIS` | `0x002` | курсор видим |
| `CURSOR_INS` | `0x004` | блочный курсор |
| `SHADOW` | `0x008` | есть тень |
| `ACTIVE` | `0x010` | в активном окне |
| `SELECTED` | `0x020` | текущее у владельца |
| `FOCUSED` | `0x040` | в фокусе |
| `DRAGGING` | `0x080` | перетаскивается |
| `DISABLED` | `0x100` | недоступно |
| `MODAL` | `0x200` | модально |
| `DEFAULT` | `0x400` | кнопка по умолчанию |
| `EXPOSED` | `0x800` | видно на экране |

## `of` — параметры (`ViewState::options`)

| Константа | Значение | Смысл |
|-----------|----------|-------|
| `SELECTABLE` | `0x001` | может получать фокус |
| `TOP_SELECT` | `0x002` | при выборе поднимается наверх |
| `FIRST_CLICK` | `0x004` | первый щелчок обрабатывается |
| `FRAMED` | `0x008` | есть рамка |
| `PRE_PROCESS` | `0x010` | фокусные события до текущего |
| `POST_PROCESS` | `0x020` | фокусные события после текущего |
| `BUFFERED` | `0x040` | не используется |
| `TILEABLE` | `0x080` | участвует в мозаике и каскаде |
| `CENTER_X` | `0x100` | центрировать по горизонтали |
| `CENTER_Y` | `0x200` | центрировать по вертикали |
| `CENTERED` | `0x300` | центрировать |
| `VALIDATE` | `0x400` | `valid()` при потере фокуса |

## `gf` — изменение размера (`ViewState::grow_mode`)

| Константа | Значение | Смысл |
|-----------|----------|-------|
| `GROW_LO_X` | `0x01` | левая граница следует за правым краем владельца |
| `GROW_LO_Y` | `0x02` | верхняя — за нижним |
| `GROW_HI_X` | `0x04` | правая — за правым |
| `GROW_HI_Y` | `0x08` | нижняя — за нижним |
| `GROW_ALL` | `0x0F` | все четыре |
| `GROW_REL` | `0x10` | пропорционально |
| `FIXED` | `0x20` | размер не ограничен владельцем |

## `dm` — перетаскивание (`ViewState::drag_mode`)

`DRAG_MOVE` (`0x01`), `DRAG_GROW` (`0x02`), `DRAG_GROW_LEFT` (`0x04`),
`LIMIT_LO_X` (`0x10`), `LIMIT_LO_Y` (`0x20`), `LIMIT_HI_X` (`0x40`),
`LIMIT_HI_Y` (`0x80`), `LIMIT_ALL` (`0xF0`). По умолчанию — `LIMIT_LO_Y`
(окно не уходит выше верхнего края рабочего стола).

## `wf` — флаги окна (`Window::flags`)

| Константа | Значение | Смысл |
|-----------|----------|-------|
| `MOVE` | `0x01` | можно двигать |
| `GROW` | `0x02` | можно менять размер |
| `CLOSE` | `0x04` | кнопка закрытия `[■]` |
| `ZOOM` | `0x08` | кнопка распахивания `[↑]` |

`window::MIN_WIN_SIZE` — минимальный размер окна (16×6).

## `bf` — флаги кнопки

`NORMAL` (`0x00`), `DEFAULT` (`0x01`), `LEFT_JUST` (`0x02`),
`BROADCAST` (`0x04`), `GRAB_FOCUS` (`0x08`).

## `mf` — окна сообщений

| Вид | Значение | Кнопки | Значение |
|-----|----------|--------|----------|
| `WARNING` | `0x0000` | `YES_BUTTON` | `0x0100` |
| `ERROR` | `0x0001` | `NO_BUTTON` | `0x0200` |
| `INFORMATION` | `0x0002` | `OK_BUTTON` | `0x0400` |
| `CONFIRMATION` | `0x0003` | `CANCEL_BUTTON` | `0x0800` |
| | | `YES_NO_CANCEL` | да + нет + отмена |
| | | `OK_CANCEL` | OK + отмена |

## Флаги элементов

| Модуль | Константы |
|--------|-----------|
| `cf` (многопозиционные флажки) | `ONE_BIT` `0x0101`, `TWO_BITS` `0x0203`, `FOUR_BITS` `0x040F`, `EIGHT_BITS` `0x08FF` — старший байт: бит на пункт, младший: маска |
| `cbx` (`Combo`) | `ONLY_LIST` 1, `DISPOSES_LIST` 2, `NO_TRANSFER` 4 |
| `il` (`InputLong`) | `HEX` 1, `BLANK_EQ_ZERO` 2, `DISPLAY_HEX` 4 |
| `fd` (`FileDialog`) | `OK_BUTTON` 1, `OPEN_BUTTON` 2, `REPLACE_BUTTON` 4, `CLEAR_BUTTON` 8, `HELP_BUTTON` `0x10`, `NO_LOAD_DIR` `0x100` |
| `cd` (`ChDirDialog`) | `NORMAL` 0, `NO_LOAD_DIR` 1, `HELP_BUTTON` 2 |
| `ef` (редактор) | `CASE_SENSITIVE` 1, `WHOLE_WORDS_ONLY` 2, `PROMPT_ON_REPLACE` 4, `REPLACE_ALL` 8, `DO_REPLACE` `0x10`, `BACKUP_FILES` `0x100` |
| `outline::ov` | `EXPANDED` 1, `CHILDREN` 2, `LAST` 4 |

## Контексты справки

`view::HC_NO_CONTEXT` = 0 (нет контекста), `view::HC_DRAGGING` = 1
(окно перетаскивают). Свои контексты — с 2 (так нумерует и `tvhc`).

## Прочие константы

| Константа | Значение |
|-----------|----------|
| `history::HISTORY_LIMIT` | 32 строки в списке истории |
| `editor::TAB_SIZE` | 8 |
| `program::DOUBLE_CLICK` | 400 мс — интервал двойного щелчка по умолчанию |
| `color::ERROR_ATTR` | `0xCF` — ошибка палитры |
| `color::FG_256`, `color::BG_256` | `1 << 24`, `1 << 25` — флаги «цвет текста / фона задан номером xterm» |
| `color::VGA_RGB` | RGB 16 цветов BIOS (как у VGA) |
| `color::GRUVBOX_RGB` | RGB 16 цветов терминальной темы gruvbox (порядок BIOS) |
| `color::SHADOW_ATTR_256` | тень при 256-цветной палитре |
| `color::palettes::GRUVBOX` | палитра приложения по умолчанию (тема gruvbox) |
| `color::palettes::gruvbox::*` | номера цветов gruvbox в палитре xterm: `BG0H`…`BG4`, `GRAY`, `FG4`…`FG0`, `RED`…`ORANGE`, `NRED`…`NORANGE` |
| `color::SHADOW_ATTR` | `0x08` — тень |
| `listbox::EMPTY_TEXT` | `"<empty>"` (и в пустой таблице) |
| `table::DEFAULT_TABLE_COLORS` | цвета таблицы, если у владельца нет подходящей палитры |
| `treeview::DEFAULT_TREE_COLORS` | то же для дерева `TreeView` |
| `TreeGlyphs::UNICODE`, `TreeGlyphs::ASCII` | символы дерева |
| `editor::UNTITLED` | `"Untitled"` |
| `help::HELP_WIN_TITLE`, `help::NO_HELP` | заголовок окна справки, текст «нет справки» |
| `validate::PICTURE_ERROR` | текст ошибки маски |
| `frame::CLOSE_ICON`, `ZOOM_ICON`, `UNZOOM_ICON`, `DRAG_ICON`, `DRAG_LEFT_ICON` | значки рамки |

Палитры — `color::palettes::*` ([глава 11](11-colors.md)).
