//! Документ формы: дерево раскладок и виджетов, операции правки и файл
//! `.tvui` (JSON — как `.ui` у Qt Designer, только читается глазами).
//!
//! ```json
//! {
//!   "tvcreator": 1,
//!   "name": "LoginDialog",
//!   "title": "Вход",
//!   "kind": "dialog",
//!   "size": [40, 12],
//!   "auto_size": true,
//!   "command_base": 100,
//!   "layout": {
//!     "type": "vbox", "margins": [2, 1, 2, 0],
//!     "items": [
//!       {"type": "form", "items": [
//!         {"type": "label", "name": "label1", "text": "~И~мя:", "link": "user"},
//!         {"type": "input", "name": "user", "max_len": 30}
//!       ]},
//!       {"type": "stretch", "factor": 1},
//!       {"type": "hbox", "items": [
//!         {"type": "stretch", "factor": 1},
//!         {"type": "button", "name": "ok", "text": "O~K~", "command": "OK", "default": true}
//!       ]}
//!     ]
//!   }
//! }
//! ```

use tvision::json::{parse_json, Json};
use tvision::layout::Alignment;

/// Версия формата файла.
pub const FORMAT_VERSION: i64 = 1;

/// Значки пружины и промежутка в палитре и дереве объектов.
pub const STRETCH_ICON: char = '↔';
pub const SPACE_ICON: char = '·';

/// Общий предел записей и байт журнала для файла и редактора свойств.
pub(crate) const LOG_MAX: i64 = 1_000_000_000;

mod doc;
mod json;
mod kinds;
mod names;
mod node;
mod operations;
mod validation;
mod values;
pub(crate) use validation::FormProblem;
pub(crate) use values::{duration_bounds, valid_duration, valid_time};
#[cfg(test)]
mod tests;

pub use json::align_from;
use json::{node_from_json, node_to_json};
pub use kinds::{FormKind, LayoutKind, WidgetKind};
pub use names::{check_states, command_value, custom_commands, is_command_name, is_ident, is_type_name, state_bits, BUILTIN_COMMANDS};
pub use node::{FormDoc, ItemProps, Node, NodeKind, Widget};
