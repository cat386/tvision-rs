//! Ограниченный VT-экран и кодирование клавиш для PTY/ConPTY.
mod keys;
mod parser;
mod screen;
pub use keys::encode_key;
pub use screen::TerminalScreen;

mod size;
pub(crate) use size::valid_size;
