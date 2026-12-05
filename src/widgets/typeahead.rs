//! Поиск по буквам в списках: пользователь набирает начало имени, и курсор
//! переходит к подходящей строке.
//!
//! * [`TypeAhead`] — набранная строка поиска. С таймаутом (как в дереве):
//!   если пауза между буквами дольше таймаута, поиск начинается заново;
//!   без таймаута (как в списке файлов диалога) строка живёт, пока её не
//!   сбросит другая клавиша;
//! * [`find_cyclic`] — поиск совпадения по кругу от заданной строки
//!   (повтор той же буквы — к следующему совпадению).
//!
//! Где что используется и чем поиск отличается:
//!
//! | элемент            | строка поиска   | откуда ищет            | сравнение |
//! |--------------------|-----------------|------------------------|-----------|
//! | `TreeView`         | с таймаутом     | по кругу от курсора    | начало, без регистра |
//! | `FileDialog` (список) | без таймаута | с начала списка        | начало, без регистра |
//! | `FilePanel`, Alt+буква | одна буква  | по кругу от курсора    | начало, без регистра |
//! | `FilePanel`, Ctrl+S | своя (режим поиска) | с начала, потом по кругу | начало или вхождение |
//! | `Combo` (список)   | одна буква      | с начала списка        | начало, заглавными |

use std::time::{Duration, Instant};

/// Набранная строка поиска по буквам.
#[derive(Clone, Debug, Default)]
pub(crate) struct TypeAhead {
    text: String,
    /// Когда набрана последняя буква (только при таймауте).
    at: Option<Instant>,
    /// Пауза, после которой поиск начинается заново (`None` — без таймаута).
    timeout: Option<Duration>,
}

impl TypeAhead {
    /// Строка поиска; `timeout` — пауза, после которой поиск начинается
    /// заново (`None` — не начинается).
    pub(crate) fn new(timeout: Option<Duration>) -> Self {
        TypeAhead { text: String::new(), at: None, timeout }
    }

    /// Добавить букву и вернуть строку поиска. При таймауте строка
    /// сначала сбрасывается, если с прошлой буквы прошло слишком много
    /// времени.
    pub(crate) fn push(&mut self, c: char) -> &str {
        if let Some(timeout) = self.timeout {
            let now = Instant::now();
            if self.at.map(|t| now.duration_since(t) > timeout).unwrap_or(true) {
                self.text.clear();
            }
            self.at = Some(now);
        }
        self.text.push(c);
        &self.text
    }

    /// Убрать последнюю букву (например, если совпадения нет или нажат
    /// Backspace). `None` — строка была пуста.
    pub(crate) fn pop(&mut self) -> Option<char> {
        self.text.pop()
    }

    /// Начать поиск заново.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
    }

    /// Строка поиска пуста.
    pub(crate) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Набрана ровно одна буква: повтор буквы ищет следующее совпадение.
    pub(crate) fn is_first(&self) -> bool {
        self.text.chars().count() == 1
    }
}

/// Первая строка из `start`, `start + 1`, …, `n - 1`, `0`, …, для
/// которой `hit` вернула `true` (`start` может быть и `n`: тогда поиск
/// идёт с начала). `None` — ни одна не подошла.
pub(crate) fn find_cyclic(n: usize, start: usize, mut hit: impl FnMut(usize) -> bool) -> Option<usize> {
    (0..n).map(|k| (start + k) % n).find(|&i| hit(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_ahead_without_timeout() {
        let mut t = TypeAhead::new(None);
        assert_eq!(t.push('a'), "a");
        assert!(t.is_first());
        assert_eq!(t.push('b'), "ab");
        assert!(!t.is_first());
        assert_eq!(t.pop(), Some('b'));
        assert_eq!(t.push('c'), "ac");
        t.clear();
        assert!(t.is_empty());
        assert_eq!(t.pop(), None);
    }

    #[test]
    fn type_ahead_timeout() {
        let mut t = TypeAhead::new(Some(Duration::from_millis(0)));
        t.push('a');
        std::thread::sleep(Duration::from_millis(5));
        // Пауза дольше таймаута — поиск с начала.
        assert_eq!(t.push('b'), "b");
        let mut t = TypeAhead::new(Some(Duration::from_secs(60)));
        t.push('a');
        assert_eq!(t.push('b'), "ab");
    }

    #[test]
    fn cyclic() {
        let names = ["яблоко", "груша", "ягода", "слива"];
        let hit = |i: usize| names[i].starts_with('я');
        assert_eq!(find_cyclic(4, 0, hit), Some(0));
        assert_eq!(find_cyclic(4, 1, hit), Some(2));
        assert_eq!(find_cyclic(4, 3, hit), Some(0)); // по кругу
        assert_eq!(find_cyclic(4, 4, hit), Some(0)); // старт за концом
        assert_eq!(find_cyclic(0, 0, hit), None);
        assert_eq!(find_cyclic(4, 0, |_| false), None);
    }
}
