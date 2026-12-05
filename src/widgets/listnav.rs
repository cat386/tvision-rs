//! Общая навигация клавишами по спискам: ↑ ↓ PgUp PgDn Home End.
//!
//! Списки в библиотеке понимают эти клавиши немного по-разному — так было
//! в оригинальном Turbo Vision, и так привыкли пользователи:
//!
//! | элемент          | Home / End                 | Ctrl+Home / End | Ctrl+PgUp / PgDn |
//! |------------------|----------------------------|-----------------|------------------|
//! | `ListBox`        | начало / конец страницы    | первая / последняя | первая / последняя |
//! | `Outline`        | начало / конец страницы    | —               | первая / последняя |
//! | `TreeView`       | первая / последняя         | то же           | первая / последняя |
//! | `CommandPalette` | первая / последняя         | то же           | —                |
//! | `FilePanel`      | первая / последняя         | то же           | — (каталог выше) |
//! | `Table`          | — (первый/последний столбец) | первая / последняя | первая / последняя |
//!
//! Поэтому раскладку задаёт сам элемент ([`ListKeys`]), а здесь — только
//! общий разбор клавиши ([`ListKeys::action`]) и расчёт новой строки
//! ([`ListMove::target`]).

use crate::event::{Key, Mods};

/// Движение курсора по списку.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListMove {
    /// На строку вверх.
    Up,
    /// На строку вниз.
    Down,
    /// На страницу вверх.
    PageUp,
    /// На страницу вниз.
    PageDown,
    /// К первой видимой строке.
    PageStart,
    /// К последней видимой строке.
    PageEnd,
    /// К первой строке списка.
    First,
    /// К последней строке списка.
    Last,
}

impl ListMove {
    /// Новая строка курсора. `cur` — текущая строка, `len` — сколько строк
    /// в списке, `top` — первая видимая, `visible` — сколько строк видно,
    /// `step` — на сколько листают PgUp и PgDn. Результат всегда в пределах
    /// списка (для пустого списка — 0).
    pub(crate) fn target(self, cur: usize, len: usize, top: usize, visible: usize, step: usize) -> usize {
        let last = len.saturating_sub(1);
        match self {
            ListMove::Up => cur.saturating_sub(1),
            ListMove::Down => (cur + 1).min(last),
            ListMove::PageUp => cur.saturating_sub(step),
            ListMove::PageDown => (cur + step).min(last),
            ListMove::PageStart => top,
            ListMove::PageEnd => (top + visible).saturating_sub(1).min(last),
            ListMove::First => 0,
            ListMove::Last => last,
        }
    }
}

/// Что делают Home и End без Ctrl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HomeEnd {
    /// К первой и последней строке списка — с любыми модификаторами.
    List,
    /// К первой и последней видимой строке (как `TListViewer`).
    Page,
    /// Не обрабатываются (у таблицы это клавиши столбцов).
    Ignore,
}

/// Раскладка клавиш списка.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ListKeys {
    /// Что делают Home и End.
    pub home_end: HomeEnd,
    /// Ctrl+Home и Ctrl+End — к первой и последней строке (при
    /// [`HomeEnd::List`] это и так так).
    pub ctrl_home_end: bool,
    /// Ctrl+PgUp и Ctrl+PgDn — к первой и последней строке.
    pub ctrl_page: bool,
}

impl ListKeys {
    /// Движение по клавише `key` с модификаторами `mods` или `None`, если
    /// клавиша не про движение по списку. ↑ ↓ PgUp PgDn — только без
    /// модификаторов (если элементу безразличен Shift, он убирает его
    /// сам перед вызовом).
    pub(crate) fn action(self, key: Key, mods: Mods) -> Option<ListMove> {
        match (key, mods) {
            (Key::Up, Mods::NONE) => Some(ListMove::Up),
            (Key::Down, Mods::NONE) => Some(ListMove::Down),
            (Key::PgUp, Mods::NONE) => Some(ListMove::PageUp),
            (Key::PgDn, Mods::NONE) => Some(ListMove::PageDown),
            (Key::PgUp, Mods::CTRL) if self.ctrl_page => Some(ListMove::First),
            (Key::PgDn, Mods::CTRL) if self.ctrl_page => Some(ListMove::Last),
            (Key::Home, _) if self.home_end == HomeEnd::List => Some(ListMove::First),
            (Key::End, _) if self.home_end == HomeEnd::List => Some(ListMove::Last),
            (Key::Home, Mods::NONE) if self.home_end == HomeEnd::Page => Some(ListMove::PageStart),
            (Key::End, Mods::NONE) if self.home_end == HomeEnd::Page => Some(ListMove::PageEnd),
            (Key::Home, Mods::CTRL) if self.ctrl_home_end => Some(ListMove::First),
            (Key::End, Mods::CTRL) if self.ctrl_home_end => Some(ListMove::Last),
            _ => None,
        }
    }
}

/// Без Shift — для элементов, которым он безразличен (или которые
/// расширяют им выделение).
pub(crate) fn without_shift(m: Mods) -> Mods {
    Mods { shift: false, ..m }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTBOX: ListKeys = ListKeys { home_end: HomeEnd::Page, ctrl_home_end: true, ctrl_page: true };
    const PALETTE: ListKeys = ListKeys { home_end: HomeEnd::List, ctrl_home_end: false, ctrl_page: false };
    const TABLE: ListKeys = ListKeys { home_end: HomeEnd::Ignore, ctrl_home_end: true, ctrl_page: true };

    #[test]
    fn targets() {
        // 100 строк, видны 20..30, курсор на 25, страница 10.
        let t = |m: ListMove| m.target(25, 100, 20, 10, 10);
        assert_eq!(t(ListMove::Up), 24);
        assert_eq!(t(ListMove::Down), 26);
        assert_eq!(t(ListMove::PageUp), 15);
        assert_eq!(t(ListMove::PageDown), 35);
        assert_eq!(t(ListMove::PageStart), 20);
        assert_eq!(t(ListMove::PageEnd), 29);
        assert_eq!(t(ListMove::First), 0);
        assert_eq!(t(ListMove::Last), 99);
        // Края и пустой список.
        assert_eq!(ListMove::Up.target(0, 5, 0, 10, 10), 0);
        assert_eq!(ListMove::PageDown.target(3, 5, 0, 10, 10), 4);
        assert_eq!(ListMove::PageEnd.target(3, 5, 0, 10, 10), 4);
        assert_eq!(ListMove::Last.target(0, 0, 0, 10, 10), 0);
    }

    #[test]
    fn layouts() {
        assert_eq!(LISTBOX.action(Key::Home, Mods::NONE), Some(ListMove::PageStart));
        assert_eq!(LISTBOX.action(Key::Home, Mods::CTRL), Some(ListMove::First));
        assert_eq!(LISTBOX.action(Key::PgDn, Mods::CTRL), Some(ListMove::Last));
        assert_eq!(LISTBOX.action(Key::Up, Mods::SHIFT), None);
        assert_eq!(PALETTE.action(Key::End, Mods::SHIFT), Some(ListMove::Last));
        assert_eq!(PALETTE.action(Key::PgUp, Mods::CTRL), None);
        assert_eq!(TABLE.action(Key::Home, Mods::NONE), None);
        assert_eq!(TABLE.action(Key::End, Mods::CTRL), Some(ListMove::Last));
        assert_eq!(without_shift(Mods::SHIFT), Mods::NONE);
    }
}
