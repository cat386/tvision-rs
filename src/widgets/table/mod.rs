//! Таблица (`Table`) — просмотр и правка данных в строках и столбцах.
//!
//! В оригинальном Turbo Vision таблицы не было; этот элемент написан для
//! tvision-rs в том же стиле, что `TListViewer`.
//!
//! Данные таблица берёт у **модели** — типа с трейтом [`TableModel`]. Модель
//! спрашивают только о видимых ячейках, поэтому таблица одинаково быстро
//! показывает и десять строк, и миллионы (например, строки, которые
//! вычисляются на лету или читаются из файла по мере прокрутки).
//!
//! Готовые модели:
//! * [`VecTableModel`] — данные в памяти (`Vec<Vec<String>>`): правка и
//!   сортировка уже реализованы;
//! * [`FnTableModel`] — «виртуальная» модель: число строк и столбцов плюс
//!   функция, возвращающая текст ячейки.
//! * [`SortFilterModel`] — фильтрация и сортировка поверх исходной модели
//!   без перестановки её строк; клон ручки остаётся у приложения.
//!
//! [`TreeTable`] использует тот же Table для дерева с колонками;
//! данные задаются узлами [`TreeTableNode`].
//!
//! Что настраивается:
//! * столбцы ([`TableColumn`]): заголовок, ширина и её пределы,
//!   выравнивание, видимость, можно ли менять ширину и сортировать;
//! * таблица: строка заголовков, линии сетки, номера строк, закреплённые
//!   слева столбцы, выбор ячейки или целой строки, выделение нескольких
//!   строк, правка ячеек, сортировка щелчком по заголовку, изменение
//!   ширины мышью и клавишами, «зебра», свои цвета ([`TableColors`]).
//!
//! Клавиши: стрелки, PgUp/PgDn, Home/End (первый/последний столбец),
//! Ctrl+Home/Ctrl+End или Ctrl+PgUp/Ctrl+PgDn (первая/последняя строка),
//! Shift+↑/↓ и пробел — выделение строк (при `multi_select`), Ctrl+A —
//! выделить всё, Ctrl+←/→ — ширина текущего столбца, Ctrl+C / Ctrl+Ins —
//! копировать (ячейку или выделенные строки, через табуляцию), F2 или
//! любая буква — правка ячейки (Enter — сохранить, Esc — отменить),
//! Enter — «выбрать» (`cm::LIST_ITEM_SELECTED`; клавиша идёт дальше, и в
//! диалоге срабатывает кнопка по умолчанию).
//!
//! Мышь: щелчок — ячейка, щелчок по заголовку — сортировка, протяжка
//! границы заголовка — ширина столбца, двойной щелчок — выбрать или
//! править, колесо — прокрутка (с Shift — по столбцам).
//!
//! Сообщения владельцу (`Broadcast`, `Info::Id(id таблицы)`):
//! `cm::TABLE_CURSOR_MOVED`, `cm::TABLE_CELL_EDITED`,
//! `cm::LIST_ITEM_SELECTED`. Данные таблицы (`get_data`) — номер строки
//! с курсором (`Value::Int`), как у списка.

mod column;
mod details;
mod draw;
mod edit;
mod events;
mod grid;
mod log;
mod model;
mod popup;
mod proxy;
#[cfg(test)]
mod tests;
mod tree;
mod tree_model;
mod view;

pub use column::{Align, CellDisplay, CellEditor, SelectionMode, TableColors, TableColumn, DEFAULT_TABLE_COLORS};
pub use edit::{CellEditorFactory, CellValueAdapter};
pub use grid::Table;
pub use log::{LogEntry, LogLevel, LogView};
pub use model::{column_letters, natural_cmp, FnTableModel, TableModel, VecTableModel};
pub use popup::PopupEditor;
pub use proxy::SortFilterModel;
pub use tree::TreeTable;
pub use tree_model::TreeTableNode;
