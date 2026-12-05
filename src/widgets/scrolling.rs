//! Общие помощники прокрутки для списков, дерева, таблицы, редактора и
//! других прокручиваемых элементов.
//!
//! * [`keep_visible`] — правило «держать строку курсора в окне»: окно
//!   сдвигается на наименьшее расстояние, чтобы строка стала видна;
//! * [`changed`] — «отправлять полосам прокрутки только новое»: элементы
//!   помнят, что сообщили полосам в прошлый раз, и не шлют то же самое;
//! * [`set_scroll_bar`] — сообщение `cm::SCROLL_BAR_SET` полосе, если она
//!   есть;
//! * [`is_own_bar`] — пришедшее от полосы сообщение относится к нашим
//!   полосам (вертикальной или горизонтальной).
//!
//! Размер страницы и шаг стрелки у каждого элемента свои (у списка в
//! несколько столбцов стрелка листает столбец, у редактора горизонтальная
//! страница — половина ширины), поэтому их передаёт сам элемент.

use std::ops::{Add, Sub};

use crate::event::{cm, Info};
use crate::view::{Ctx, ViewId};

/// Новая первая видимая строка окна высотой `page`, начинающегося со
/// строки `top`, при которой строка `item` видна. Если строка уже видна,
/// окно не двигается; если она выше — становится первой; если ниже —
/// последней.
///
/// Работает и с номерами (`usize`), и с экранными координатами (`i32`).
pub(crate) fn keep_visible<T>(top: T, item: T, page: T) -> T
where
    T: Copy + PartialOrd + Add<Output = T> + Sub<Output = T> + From<u8>,
{
    if item < top {
        item
    } else if item >= top + page {
        item + T::from(1) - page
    } else {
        top
    }
}

/// Сравнивает `key` с тем, что запомнено в `last`. Если отличается —
/// запоминает новое и возвращает `true` (полосам пора сообщить новые
/// значения); если то же самое — возвращает `false`.
pub(crate) fn changed<K: PartialEq>(last: &mut Option<K>, key: K) -> bool {
    if last.as_ref() == Some(&key) {
        return false;
    }
    *last = Some(key);
    true
}

/// Сообщает полосе прокрутки `bar` (если она задана) положение `value`
/// в пределах `0..=max`, размер страницы `page` и шаг стрелки `arrow`.
pub(crate) fn set_scroll_bar(ctx: &mut Ctx, bar: Option<ViewId>, value: i32, max: i32, page: i32, arrow: i32) {
    if let Some(id) = bar {
        ctx.message(cm::SCROLL_BAR_SET, Info::Scroll { id, value, min: 0, max, page, arrow });
    }
}

/// Полоса `sb` — одна из наших: вертикальная `v` или горизонтальная `h`.
pub(crate) fn is_own_bar(sb: ViewId, v: Option<ViewId>, h: Option<ViewId>) -> bool {
    Some(sb) == v || Some(sb) == h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_visible_moves_window_minimally() {
        // Окно 10..15 (5 строк).
        assert_eq!(keep_visible(10usize, 12, 5), 10); // видна — на месте
        assert_eq!(keep_visible(10usize, 7, 5), 7); // выше — первая
        assert_eq!(keep_visible(10usize, 15, 5), 11); // ниже — последняя
        assert_eq!(keep_visible(10usize, 30, 5), 26);
        assert_eq!(keep_visible(0i32, 3, 0), 4); // окно нулевой высоты
        assert_eq!(keep_visible(5i32, 2, 3), 2);
    }

    #[test]
    fn changed_remembers_last_key() {
        let mut last = None;
        assert!(changed(&mut last, (1, 2)));
        assert!(!changed(&mut last, (1, 2)));
        assert!(changed(&mut last, (1, 3)));
        assert_eq!(last, Some((1, 3)));
    }

    #[test]
    fn own_bars() {
        assert!(is_own_bar(5, Some(5), None));
        assert!(is_own_bar(7, Some(5), Some(7)));
        assert!(!is_own_bar(6, Some(5), Some(7)));
        assert!(!is_own_bar(6, None, None));
    }
}
