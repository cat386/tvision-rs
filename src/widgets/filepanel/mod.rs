//! Файловая панель (`FilePanel`) и пара панелей (`DualPanel`) — по мотивам
//! консольного файлового менеджера [lfm](https://inigo.katxi.org/devel/lfm/)
//! (Last File Manager, Iñigo Serna).
//!
//! Что умеет панель (как в lfm):
//! * **вкладки** — у каждой свой каталог, курсор, выделение, фильтр и
//!   история; заголовки вкладок — в верхней рамке;
//! * **фильтр** вкладки — glob-шаблоны того, что *скрыть*, через запятую;
//!   `!` — исключение: `*.o,*.tmp` прячет объектные и временные файлы,
//!   `*,!*.rs` оставляет только `.rs`. Каталоги фильтр не прячет;
//! * скрытые файлы (точечные; на Windows — и с атрибутом «скрытый»);
//! * **сортировка** по имени, расширению, размеру, времени или без неё,
//!   в обратном порядке; каталоги — сверху;
//! * **выделение**: Ins/пробел, по шаблону ([`FilePanel::mark_glob`]),
//!   инверсия;
//! * **быстрый поиск**: Ctrl+S и набор имени, Alt+буква — к первому файлу на
//!   эту букву;
//! * **виртуальная панель** («panelize» lfm): список найденных файлов из
//!   разных каталогов ([`FilePanel::set_listing`]);
//! * цвета по типам файлов (каталоги, программы, ссылки, архивы,
//!   изображения, звук, видео, документы, исходники, данные, временные);
//! * размеры каталогов по запросу ([`FilePanel::calc_dir_sizes`]).
//!
//! Клавиши панели: ↑ ↓ PgUp PgDn Home End, ← или Backspace — наверх,
//! → — в каталог, Enter — в каталог или «выполнить» (команда
//! [`cm::FILE_PANEL_EXECUTE`](crate::event::cm::FILE_PANEL_EXECUTE)), Ins / пробел — выделить, Ctrl+R — перечитать,
//! Ctrl+S — поиск по имени, Alt+буква — к файлу на букву. Мышь: щелчок —
//! курсор, двойной — Enter, правая кнопка — выделить, колесо — прокрутка,
//! щелчок по вкладке в рамке — переключить.
//!
//! Остальное (копирование, переименование, диалоги) делает программа через
//! методы панели — см. пример `examples/lfm.rs` и [`crate::fileops`].

mod colors;
mod dual;
mod entry;
mod filter;
mod format;
mod panel;
#[cfg(test)]
mod tests;
mod view;

pub use colors::FilePanelColors;
pub use dual::DualPanel;
pub use entry::{class_by_name, FileClass, FileKind, PanelEntry, SortMode, FILE_CLASSES};
pub use filter::{glob_match, FileFilter};
pub use format::{available_roots, format_size_full, format_size_short, format_time_full, format_time_short};
pub use panel::{FilePanel, HISTORY_LIMIT};
