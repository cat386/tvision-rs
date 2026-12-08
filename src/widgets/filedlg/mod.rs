//! Файловые диалоги: `TFileDialog` (открыть/сохранить файл), `TFileList`,
//! `TFileInputLine`, `TFileInfoPane`, `TChDirDialog` (смена каталога),
//! `TDirListBox` (дерево каталогов). Файлы `tfildlg.cpp`, `tfillist.cpp`,
//! `stddlg.cpp`, `tchdrdlg.cpp`, `tdirlist.cpp`.
//!
//! Вместо `findfirst`/`findnext` из DOS используется `std::fs::read_dir`;
//! шаблоны имён (`*.txt`, `data?.csv`) сопоставляются функцией [`wild_match`].

use crate::locale::tr;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::time::SystemTime;

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key};
use crate::geometry::{Point, Rect};
use crate::text::to_upper;
use crate::view::{gf, of, Ctx, DrawCtx, Value, View, ViewId, ViewState};
use crate::widgets::button::{bf, Button};
use crate::widgets::dialog::Dialog;
use crate::widgets::filepanel::available_roots;
use crate::widgets::history::History;
use crate::widgets::inputline::InputLine;
use crate::widgets::listbox::ListBox;
use crate::widgets::msgbox::{build_message_box, mf};
use crate::widgets::scrollbar::ScrollBar;
use crate::widgets::statictext::Label;
use crate::widgets::typeahead::TypeAhead;
use crate::widgets::window::wf;

/// Флаги файлового диалога (`fdXXX`).
pub mod fd {
    pub const OK_BUTTON: u16 = 0x0001;
    pub const OPEN_BUTTON: u16 = 0x0002;
    pub const REPLACE_BUTTON: u16 = 0x0004;
    pub const CLEAR_BUTTON: u16 = 0x0008;
    pub const HELP_BUTTON: u16 = 0x0010;
    /// Не читать каталог при создании.
    pub const NO_LOAD_DIR: u16 = 0x0100;
    /// Кнопка «Диск…» (выбор диска). На Windows она есть всегда; флаг
    /// добавляет её и в других системах (там в списке — `/`, домашний
    /// каталог и точки монтирования).
    pub const DRIVE_BUTTON: u16 = 0x0020;
}

/// Тексты диалога (в оригинале — статические поля `TFileDialog`).
pub struct FileDialogText;
impl FileDialogText {
    pub const FILES: &'static str = "~F~iles";
    pub const OPEN: &'static str = "~O~pen";
    pub const OK: &'static str = "O~K~";
    pub const REPLACE: &'static str = "~R~eplace";
    pub const CLEAR: &'static str = "~C~lear";
    pub const CANCEL: &'static str = "Cancel";
    pub const HELP: &'static str = "~H~elp";
    pub const INVALID_DRIVE: &'static str = "Invalid drive or directory";
    pub const INVALID_FILE: &'static str = "Invalid file name";
    pub const DRIVE: &'static str = "~D~rive...";
}

mod chdir;
mod dialog;
mod drive;
mod entries;
mod info;
mod list;
#[cfg(test)]
mod tests;

pub use chdir::{cd, ChDirDialog, DirListBox};
pub use dialog::{normalize, FileDialog};
#[cfg(test)]
use drive::drive_label;
pub use drive::{current_drive, root_of, DriveDialog};
use drive::{drive_button_wanted, drive_choice};
#[cfg(test)]
use entries::compare_entries;
pub use entries::{civil_time, is_wild, read_directory, wild_match, FileEntry};
pub use info::FileInfoPane;
pub use list::FileList;
