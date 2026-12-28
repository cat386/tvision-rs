//! # tvision-rs
//!
//! Порт библиотеки текстового интерфейса **Turbo Vision**
//! (современная версия — <https://github.com/magiblot/tvision>) с C++ на Rust.
//!
//! Подробное руководство на русском языке — в каталоге `docs/` репозитория
//! (начните с `docs/README.md`).
//!
//! ## Соответствие классов C++ и типов Rust
//!
//! | C++ (tvision)        | Rust (этот крейт)                      |
//! |----------------------|----------------------------------------|
//! | `TPoint`, `TRect`    | [`Point`], [`Rect`]                    |
//! | `TDrawBuffer`        | [`DrawBuffer`]                         |
//! | `TEvent`             | [`Event`]                              |
//! | `TView`              | трейт [`View`] + структура [`ViewState`] |
//! | `TGroup`             | [`Group`]                              |
//! | `TProgram`/`TApplication` | [`Program`] + трейт [`AppHandler`] |
//! | `TWindow`, `TFrame`  | [`Window`], [`Frame`]                  |
//! | `TDesktop`, `TBackground` | [`Desktop`], [`Background`]       |
//! | `TMenuBar`, `TMenuBox`, `TMenu`, `TMenuItem` | [`MenuBar`], [`Menu`], [`MenuItem`] |
//! | `TStatusLine`, `TStatusDef`, `TStatusItem` | [`StatusLine`], [`StatusDef`], [`StatusItem`] |
//! | `TDialog`            | [`Dialog`]                             |
//! | `TButton`            | [`Button`]                             |
//! | `TStaticText`, `TLabel` | [`StaticText`], [`Label`]           |
//! | `TInputLine`         | [`InputLine`]                          |
//! | `TCheckBoxes`, `TRadioButtons` | [`CheckBoxes`], [`RadioButtons`] |
//! | `TScrollBar`         | [`ScrollBar`]                          |
//! | `TListViewer`, `TListBox` | [`ListBox`]                       |
//! | `messageBox()`, `inputBox()` | [`message_box`], [`input_box`] |
//! | `TValidator` и наследники | трейт [`Validator`], [`PictureValidator`], [`RangeValidator`] ... |
//! | `THistory`, `THistoryWindow` | [`History`], [`HistoryWindow`] |
//! | `TScroller`, `TTerminal` | [`Scroller`], [`Terminal`] |
//! | `TEditor`, `TMemo`, `TFileEditor`, `TEditWindow`, `TIndicator` | [`Editor`], [`Memo`], [`FileEditor`], [`EditWindow`], [`Indicator`] |
//! | `TFileDialog`, `TChDirDialog` | [`FileDialog`], [`ChDirDialog`] |
//! | `TOutline`, `TNode` | [`Outline`], [`Node`] |
//! | — (нет в оригинале) | [`TreeView`], [`TreeNode`] — дерево с ленивой загрузкой и флажками |
//! | — (дерево с колонками) | [`TreeTable`], [`TreeTableNode`] — иерархическая таблица |
//! | — (структурированный журнал) | [`LogView`], [`LogLevel`], [`LogEntry`] |
//! | `TColorDialog` | [`ColorDialog`] |
//! | `THelpFile`, `THelpWindow` | [`HelpFile`], [`HelpWindow`] |
//! | — (просмотр Markdown) | [`MarkdownViewer`] |
//! | — (полоса выполнения) | [`ProgressBar`] |
//! | — (вкладки) | [`TabView`] |
//! | — (передвигаемый разделитель) | [`Splitter`] |
//! | — (палитра команд с нечётким поиском) | [`CommandPalette`] |
//! | — (ползунок) | [`Slider`] |
//! | — (дата и календарь) | [`DatePicker`], [`Calendar`], [`Date`] |
//! | — (хлебные крошки) | [`Breadcrumbs`] |
//! | — (графики) | [`Sparkline`], [`BarChart`] |
//! | — (индикатор занятости) | [`Spinner`] |
//! | — (двухпозиционный переключатель) | [`Switch`] |
//! | — (компактный статус) | [`Badge`] |
//! | — (строка поиска) | [`SearchField`] |
//! | — (выбор файла) | [`FilePickerField`] |
//! | — (сводка ошибок валидации) | [`ValidationSummary`] |
//! | — (ссылка) | [`Hyperlink`] |
//! | — (лента событий) | [`Timeline`] |
//! | — (раскрываемые секции) | [`Accordion`] |
//! | — (сегментированный выбор) | [`SegmentedControl`], [`Segment`] |
//! | — (сетка свойств) | [`PropertyGrid`], [`Property`], [`PropKind`] |
//! | — (счётчик) | [`SpinBox`] |
//! | — (мастер) | [`Wizard`], [`WizardDialog`] |
//! | — (панель команд) | [`Toolbar`], [`ToolbarItem`] |
//! | — (индикатор уровня, оценка) | [`Gauge`], [`Rating`] |
//! | — (виджеты в меню и строке состояния) | [`BarWidgets`], [`BarAlignment`] |
//! | — (время и длительность) | [`TimePicker`], [`DurationEdit`] |
//! | `TMonoSelector` | [`MonoColorSelector`], [`MonoColorDialog`] |
//! | — (шестнадцатеричный просмотр) | [`HexView`] |
//! | — (сравнение текстов) | [`DiffView`] |
//! | — (уведомления и подсказки) | [`Program::notify`], [`Program::set_tooltip`], [`Toast`] |
//!
//! ## Главное архитектурное отличие от C++
//!
//! В C++ каждое представление (`TView`) хранит сырой указатель на владельца
//! (`owner`) и может напрямую вызывать его методы: `owner->setCurrent(this)`,
//! `message(owner, ...)`, `destroy(this)` и т.п. В Rust такая циклическая
//! структура ссылок неудобна и небезопасна, поэтому:
//!
//! * представления **не знают своего владельца**;
//! * всё, что в C++ делалось через `owner`, в Rust делается через контекст
//!   [`Ctx`], который передаётся в `handle_event`. Например, `ctx.select(id)`
//!   ставит в «почтовый ящик» запрос, который владелец обработает сразу после
//!   возврата из `handle_event` дочернего представления;
//! * отрисовка всегда идёт целиком в теневой буфер, а в терминал выводятся
//!   только изменившиеся ячейки — это заменяет сложную систему
//!   `drawView()/exposed()` оригинала;
//! * вложенные модальные циклы (`execView`) запускаются из [`Program`]
//!   (обычно из обработчика приложения [`AppHandler`]).

// Каждый блок `unsafe` объясняет, почему он корректен (`// SAFETY: ...`).
#![warn(clippy::undocumented_unsafe_blocks)]

pub mod boxdraw;
pub mod color;
pub mod drawbuf;
pub mod event;
pub mod event_proxy;
pub mod fileops;
mod fuzz;
pub mod geometry;
pub mod group;
pub mod json;
pub mod layout;
pub mod locale;
pub mod mvc;
pub mod platform;
pub mod program;
pub mod pty;
pub mod settings;
#[cfg(feature = "sqlite")]
pub mod sql;
#[cfg(feature = "sqlite")]
pub mod sqlite;
mod svg;
pub mod text;
pub mod theme;
pub mod view;
pub mod vt;
pub mod widgets;

pub use color::{Attr, AttrPair};
pub use drawbuf::{Cell, DrawBuffer, ScreenBuffer};
pub use event::{cm, kb, Event, Info, Key, KeyEvent, Message, Mods, MouseEvent};
pub use event_proxy::EventProxy;
pub use geometry::{Point, Rect};
pub use group::Group;
pub use program::{AppHandler, Program};
pub use view::{dm, gf, of, sf, Ctx, DrawCtx, Phase, TimerId, Value, View, ViewId, ViewState};
pub use widgets::*;
