//! Расширенные графемные кластеры UAX #29, Unicode 17.0.0.

use super::grapheme_data::{GCB, INCB, PICTOGRAPHIC};
use std::ops::Range;

fn property(c: char, table: &[(u32, u32, u8)]) -> u8 {
    let c = c as u32;
    table
        .binary_search_by(|&(lo, hi, _)| {
            if c < lo {
                std::cmp::Ordering::Greater
            } else if c > hi {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .map_or(0, |i| table[i].2)
}

fn gcb(c: char) -> u8 {
    let u = c as u32;
    if (0xAC00..=0xD7A3).contains(&u) {
        if (u - 0xAC00).is_multiple_of(28) {
            12
        } else {
            13
        }
    } else {
        property(c, GCB)
    }
}

#[derive(Default)]
pub(crate) struct Boundary {
    prev: u8,
    regional: usize,
    pictographic: bool,
    zwj_after_pictographic: bool,
    indic: u8,
}

impl Boundary {
    pub(crate) fn push(&mut self, c: char) -> bool {
        // ASCII не бывает Extended_Pictographic или InCB. Управляющие
        // категории сохраняем явно, в том числе особое правило CR × LF.
        let (b, pic, indic) = if c.is_ascii() {
            (
                match c {
                    '\r' => 1,
                    '\n' => 2,
                    '\0'..='\u{1f}' | '\u{7f}' => 3,
                    _ => 0,
                },
                false,
                0,
            )
        } else {
            (gcb(c), property(c, PICTOGRAPHIC) != 0, property(c, INCB))
        };
        let a = self.prev;
        let boundary = if a == 1 && b == 2 {
            // GB3
            false
        } else if matches!(a, 1..=3) || matches!(b, 1..=3) {
            // GB4/5
            true
        } else {
            !((a == 9 && matches!(b, 9 | 10 | 12 | 13)) // GB6
                || (matches!(a, 10 | 12) && matches!(b, 10 | 11)) // GB7
                || (matches!(a, 11 | 13) && b == 11) // GB8
                || matches!(b, 4 | 5 | 8) // GB9/9a
                || a == 7 // GB9b
                || (indic == 1 && self.indic == 2) // GB9c
                || (a == 5 && self.zwj_after_pictographic && pic) // GB11
                || (a == 6 && b == 6 && self.regional % 2 == 1)) // GB12/13
        };
        self.zwj_after_pictographic = b == 5 && self.pictographic;
        self.pictographic = pic || (b == 4 && self.pictographic);
        self.indic = match indic {
            1 => 1,
            2 => self.indic,
            3 if self.indic != 0 => 2,
            _ => 0,
        };
        self.regional = if b == 6 { self.regional + 1 } else { 0 };
        self.prev = b;
        boundary
    }
}

/// Графемы строки, без копирования и нормализации текста.
pub fn graphemes(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = s;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let mut state = Boundary::default();
        state.push(first);
        let end = rest.char_indices().skip(1).find_map(|(i, c)| state.push(c).then_some(i)).unwrap_or(rest.len());
        let (cluster, tail) = rest.split_at(end);
        rest = tail;
        Some(cluster)
    })
}

/// Диапазоны графем в массиве кодовых точек (не байтовые смещения UTF-8).
pub fn grapheme_ranges(chars: &[char]) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut start = 0;
    std::iter::from_fn(move || {
        let first = *chars.get(start)?;
        let mut state = Boundary::default();
        state.push(first);
        let end = (start + 1..chars.len()).find(|&i| state.push(chars[i])).unwrap_or(chars.len());
        let range = start..end;
        start = end;
        Some(range)
    })
}

/// Граница графемы слева от позиции, включая саму позицию, если это граница.
pub fn floor_boundary(chars: &[char], pos: usize) -> usize {
    let pos = pos.min(chars.len());
    grapheme_ranges(chars).find(|r| r.end > pos).map_or(chars.len(), |r| r.start)
}

/// Граница графемы справа от позиции, включая саму позицию, если это граница.
pub fn ceil_boundary(chars: &[char], pos: usize) -> usize {
    let pos = pos.min(chars.len());
    grapheme_ranges(chars).find(|r| r.end >= pos).map_or(chars.len(), |r| if pos == r.start { pos } else { r.end })
}

/// Предыдущая граница графемы; в начале возвращает 0.
pub fn prev_boundary(chars: &[char], pos: usize) -> usize {
    floor_boundary(chars, pos.min(chars.len()).saturating_sub(1))
}

/// Следующая граница графемы; в конце возвращает длину массива.
pub fn next_boundary(chars: &[char], pos: usize) -> usize {
    grapheme_ranges(chars).find(|r| r.end > pos).map_or(chars.len(), |r| r.end)
}

pub(crate) fn attaches_to_previous(chars: &[char], c: char) -> bool {
    if chars.is_empty() {
        return false;
    }
    let mut state = Boundary::default();
    for &ch in chars {
        state.push(ch);
    }
    !state.push(c)
}

/// Ширина одной графемы в ячейках. Emoji ZWJ, флаги, модификаторы,
/// keycap и emoji с VS16 занимают две ячейки; комбинирующие знаки — ноль.
/// Реальный шрифт и эмулятор терминала могут выбирать другую ширину.
pub fn grapheme_width(cluster: &str) -> usize {
    if cluster.len() == 1 {
        return super::char_width(cluster.as_bytes()[0] as char);
    }
    let presentation = cluster.contains('\u{FE0F}') || cluster.contains('\u{20E3}');
    cluster_width(cluster.chars(), presentation)
}

/// Та же ширина для уже сегментированного char-диапазона, без UTF-8-копии.
pub(crate) fn grapheme_width_chars(cluster: &[char]) -> usize {
    if cluster.len() == 1 && cluster[0].is_ascii() {
        return super::char_width(cluster[0]);
    }
    let presentation = cluster.contains(&'\u{FE0F}') || cluster.contains(&'\u{20E3}');
    cluster_width(cluster.iter().copied(), presentation)
}

fn cluster_width(chars: impl Iterator<Item = char> + Clone, presentation: bool) -> usize {
    let regional = chars.clone().any(|c| matches!(c, '\u{1F1E6}'..='\u{1F1FF}'));
    let emoji = regional || (presentation && chars.clone().any(|c| property(c, PICTOGRAPHIC) != 0 || matches!(c, '#' | '*' | '0'..='9')));
    if emoji {
        2
    } else {
        chars.map(super::char_width).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_classification_and_width_match_unicode_tables() {
        for byte in 0..=127u8 {
            let c = byte as char;
            let mut state = Boundary::default();
            state.push(c);
            assert_eq!(state.prev, property(c, GCB), "GCB для {byte}");
            assert_eq!(state.pictographic, property(c, PICTOGRAPHIC) != 0);
            assert_eq!(state.indic, property(c, INCB));
            let mut buf = [0; 4];
            let text = c.encode_utf8(&mut buf);
            let reference = cluster_width(text.chars(), false);
            assert_eq!(grapheme_width(text), reference);
            assert_eq!(grapheme_width_chars(&[c]), reference);
        }
    }

    #[test]
    fn unicode17_conformance() {
        let fixture = include_str!("../../tests/data/unicode17-grapheme-break.txt");
        let mut cases = 0;
        for line in fixture.lines() {
            let sample = line.split('#').next().unwrap();
            let mut chars = Vec::new();
            let mut boundaries = Vec::new();
            for token in sample.split_whitespace() {
                match token {
                    "÷" => boundaries.push(chars.len()),
                    "×" => {}
                    hex => chars.push(char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap()),
                }
            }
            if boundaries.is_empty() {
                continue;
            }
            cases += 1;
            let actual: Vec<_> = std::iter::once(0).chain(grapheme_ranges(&chars).map(|r| r.end)).collect();
            assert_eq!(actual, boundaries, "{line}");
            let text: String = chars.iter().collect();
            let widths: Vec<_> = grapheme_ranges(&chars).map(|r| grapheme_width_chars(&chars[r])).collect();
            assert_eq!(widths, graphemes(&text).map(grapheme_width).collect::<Vec<_>>(), "ширина char-диапазонов: {line}");
            let lengths: Vec<_> = graphemes(&text).map(|g| g.chars().count()).collect();
            assert_eq!(lengths, boundaries.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
        }
        assert!(cases > 700);
    }

    #[test]
    fn editing_boundaries_and_width() {
        let s = "е\u{301}👩🏽‍💻🇷🇺1️⃣";
        assert_eq!(graphemes(s).collect::<Vec<_>>(), ["е\u{301}", "👩🏽‍💻", "🇷🇺", "1️⃣"]);
        assert_eq!(graphemes(s).map(grapheme_width).collect::<Vec<_>>(), [1, 2, 2, 2]);
        let chars: Vec<_> = s.chars().collect();
        assert_eq!(floor_boundary(&chars, 1), 0);
        assert_eq!(ceil_boundary(&chars, 1), 2);
        assert_eq!(prev_boundary(&chars, 6), 2);
        assert_eq!(next_boundary(&chars, 2), 6);
        assert_eq!(ceil_boundary(&chars, 0), 0);
        assert_eq!(prev_boundary(&[], 3), 0);
    }
}
