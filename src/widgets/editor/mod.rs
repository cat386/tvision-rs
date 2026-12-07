//! Текстовый редактор: `TEditor`, `TMemo`, `TFileEditor`, `TEditWindow`,
//! `TIndicator` (файлы `teditor1.cpp`, `teditor2.cpp`, `tmemo.cpp`,
//! `tfiledtr.cpp`, `teditwnd.cpp`, `tindictr.cpp`).
//!
//! Внутреннее устройство отличается от оригинала: вместо «буфера с разрывом»
//! (gap buffer) из байтов текст хранится как массив строк из символов
//! (`Vec<Vec<char>>`). Это проще для Unicode и даёт многоуровневую отмену
//! (в оригинале отменялась только последняя правка).
//!
//! Клавиши — как в оригинале (раскладка WordStar): стрелки, Ctrl+стрелки,
//! Home/End, PgUp/PgDn, Ctrl+Home/End, Shift+движение — выделение,
//! Ins — вставка/замена, Ctrl+Y — удалить строку, Ctrl+T — удалить слово,
//! Ctrl+U (и Ctrl+Z) — отмена, Ctrl+Ins/Shift+Ins/Shift+Del/Ctrl+Del —
//! буфер обмена, Ctrl+Q F/A — поиск/замена, Ctrl+L — искать дальше,
//! Ctrl+K B/K/C/Y/H — блочные команды, Ctrl+O — автоотступ.

mod buffer;
mod commands;
mod dialogs;
mod edit;
mod file;
mod keys;
mod memo;
mod motion;
mod rust_syntax;
mod syntax;
#[cfg(test)]
mod tests;
mod view;
mod window;

pub use buffer::{ef, Editor, Pos, TAB_SIZE};
pub use commands::ec;
pub use dialogs::{display_width, find_dialog, replace_dialog};
pub use file::{absolute, FileEditor, LineEnding, MAX_FILE_SIZE, MAX_UNDO, UNTITLED};
pub use memo::Memo;
pub use rust_syntax::RustHighlighter;
pub use syntax::{Diagnostic, DiagnosticSeverity, HighlightLine, SyntaxColors, SyntaxHighlighter, SyntaxKind, SyntaxSpan};
pub use window::{EditWindow, Indicator};
