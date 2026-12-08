//! Раскладки в духе Qt: [`HBox`], [`VBox`], [`Grid`], [`Form`] и
//! распорки ([`Spacer`]).
//!
//! Обычно положение каждого элемента задаётся прямоугольником
//! (`Rect::new(x1, y1, x2, y2)`), а растягивание с окном — `grow_mode`.
//! Раскладка делает это сама: вы говорите «эти элементы — в строку, эти —
//! в столбец, между ними — пружина», а координаты считаются по размерам
//! элементов и пересчитываются, когда окно меняет размер.
//!
//! ```
//! use tvision::layout::*;
//! use tvision::*;
//!
//! fn login() -> Dialog {
//!     let mut d = Dialog::centered(40, 10, "Вход");
//!     // Размеры не важны — их расставит раскладка.
//!     let name = d.add(InputLine::new(Rect::default(), 30));
//!     let pass = d.add(InputLine::new(Rect::default(), 30));
//!     let ln = d.add(Label::new(Rect::default(), "~И~мя:", Some(name)));
//!     let lp = d.add(Label::new(Rect::default(), "~П~ароль:", Some(pass)));
//!     let ok = d.add(Button::new(Rect::default(), "O~K~", cm::OK, bf::DEFAULT));
//!     let cancel = d.add(Button::new(Rect::default(), "Отмена", cm::CANCEL, bf::NORMAL));
//!     d.set_layout(
//!         VBox::new()
//!             .margins(2, 1, 2, 0)
//!             .add(Form::new().row(ln, name).row(lp, pass))
//!             .stretch(1) // пружина: кнопки — к низу окна
//!             .add(HBox::new().stretch(1).add(ok).add(cancel)), // и к правому краю
//!     );
//!     d.adjust_size(); // размер окна — по раскладке
//!     d
//! }
//!
//! let d = login();
//! let cancel = d.win.group.children.iter().filter(|c| c.as_any().is::<Button>()).last().unwrap();
//! assert_eq!(cancel.vs().bounds().b.x, d.win.group.vs.size.x - 3); // у правого края (рамка + поле 2)
//! ```
//!
//! ## Как считаются размеры
//!
//! У каждого элемента есть **желаемый размер** (`size_hint`: у кнопки —
//! по надписи, у строки ввода — по длине…), **минимум**, **максимум** и
//! **политика** ([`Policy`]) по каждой оси. Свободное место в строке
//! раздаётся так:
//!
//! 1. если у кого-то задан **коэффициент растяжения** (`stretch`), всё
//!    место, кроме желаемого размера остальных, делится по коэффициентам
//!    (`1:3` — четверть и три четверти, что бы ни было внутри);
//! 2. иначе — элементам с политикой `Expanding` (строки ввода, таблицы,
//!    списки), поровну;
//! 3. иначе — всем, кто может расти (`Preferred`, `Minimum`).
//!
//! Если места не хватает, сжимаются элементы, которые это позволяют
//! (`Preferred`, `Maximum`, `Expanding`), но не меньше минимума.
//!
//! Скрытые элементы (`sf::VISIBLE` снят) места не занимают — как в Qt.

use crate::geometry::{Point, Rect};
use crate::group::Group;
use crate::view::ViewId;

/// «Бесконечность» для максимального размера.
pub const MAX_SIZE: i32 = i32::MAX / 4;

mod axis;
mod build;
mod item;
mod place;
mod policy;
#[cfg(test)]
mod tests;

#[cfg(test)]
use axis::split;
use axis::{distribute, fit, gap_flags, gaps, max_axes, sum_axes, Ax, AxLines, CellSpan};
pub use build::{Form, Grid, HBox, Layout, VBox};
use build::{Kind, Measure};
use item::Content;
pub use item::{item, Item, Spacer};
pub use policy::{Alignment, Margins, Policy, SizePolicy};
