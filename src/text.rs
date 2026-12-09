//! Работа с текстом: ширина символов на экране и «C-строки» с горячими клавишами.
//!
//! В tvision строки вида `"~F~ile"` означают, что буква между тильдами
//! подсвечивается и служит горячей клавишей (Alt+F). Здесь — порт функций
//! `cstrlen()`, `hotKey()` и `strwidth()` из `source/tvision/` и `ttext.cpp`.

mod grapheme;
mod grapheme_data;
pub(crate) use grapheme::attaches_to_previous;
pub(crate) use grapheme::grapheme_width_chars;
pub(crate) use grapheme::Boundary as GraphemeBoundary;
pub use grapheme::{ceil_boundary, floor_boundary, grapheme_ranges, grapheme_width, graphemes, next_boundary, prev_boundary};

/// Ширина символа в ячейках терминала: 0 (комбинирующие/управляющие),
/// 1 (обычные) или 2 (широкие — иероглифы, эмодзи).
///
/// Замена `wcwidth()` без внешних зависимостей: таблицы [`WIDE`] и
/// [`ZERO_WIDTH`] — по Unicode 15.1 (`EastAsianWidth.txt`: классы W и F;
/// нулевая ширина — основные комбинирующие знаки и невидимые символы
/// форматирования). Оригинальный tvision использует системную функцию или
/// свою таблицу (`platform/winwidth.cpp`).
///
/// Эта функция измеряет одну кодовую точку. Для пользовательского текста
/// используйте [`str_width`] и [`grapheme_width`]: они учитывают графемы.
pub fn char_width(c: char) -> usize {
    let u = c as u32;
    // Управляющие символы — нулевая ширина (на экран мы их не выводим).
    if u < 0x20 || (0x7f..0xa0).contains(&u) {
        return 0;
    }
    if u < 0x300 {
        return 1;
    }
    if in_table(u, ZERO_WIDTH) {
        return 0;
    }
    if in_table(u, WIDE) {
        return 2;
    }
    1
}

/// Есть ли `u` в отсортированной таблице непересекающихся диапазонов.
fn in_table(u: u32, table: &[(u32, u32)]) -> bool {
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < u {
                std::cmp::Ordering::Less
            } else if lo > u {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Символы нулевой ширины: комбинирующие знаки (рисуются поверх
/// предыдущей буквы), селекторы вариантов, невидимые символы
/// форматирования (ZWJ, BOM, управление направлением текста).
pub const ZERO_WIDTH: &[(u32, u32)] = &[
    (0x0300, 0x036F),
    (0x0483, 0x0489),
    (0x0591, 0x05BD),
    (0x05BF, 0x05BF),
    (0x05C1, 0x05C2),
    (0x05C4, 0x05C5),
    (0x05C7, 0x05C7),
    (0x0610, 0x061A),
    (0x061C, 0x061C),
    (0x064B, 0x065F),
    (0x0670, 0x0670),
    (0x06D6, 0x06DC),
    (0x06DF, 0x06E4),
    (0x06E7, 0x06E8),
    (0x06EA, 0x06ED),
    (0x0711, 0x0711),
    (0x0730, 0x074A),
    (0x07A6, 0x07B0),
    (0x07EB, 0x07F3),
    (0x0816, 0x0819),
    (0x081B, 0x0823),
    (0x0825, 0x0827),
    (0x0829, 0x082D),
    (0x0859, 0x085B),
    (0x0898, 0x089F),
    (0x08CA, 0x08E1),
    (0x08E3, 0x0902),
    (0x093A, 0x093A),
    (0x093C, 0x093C),
    (0x0941, 0x0948),
    (0x094D, 0x094D),
    (0x0951, 0x0957),
    (0x0962, 0x0963),
    (0x0981, 0x0981),
    (0x09BC, 0x09BC),
    (0x09C1, 0x09C4),
    (0x09CD, 0x09CD),
    (0x09E2, 0x09E3),
    (0x0A01, 0x0A02),
    (0x0A3C, 0x0A3C),
    (0x0A41, 0x0A42),
    (0x0A47, 0x0A48),
    (0x0A4B, 0x0A4D),
    (0x0A70, 0x0A71),
    (0x0A81, 0x0A82),
    (0x0ABC, 0x0ABC),
    (0x0AC1, 0x0AC5),
    (0x0AC7, 0x0AC8),
    (0x0ACD, 0x0ACD),
    (0x0B01, 0x0B01),
    (0x0B3C, 0x0B3C),
    (0x0B41, 0x0B44),
    (0x0B4D, 0x0B4D),
    (0x0BC0, 0x0BC0),
    (0x0BCD, 0x0BCD),
    (0x0C3E, 0x0C40),
    (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D),
    (0x0CBC, 0x0CBC),
    (0x0CCC, 0x0CCD),
    (0x0D41, 0x0D44),
    (0x0D4D, 0x0D4D),
    (0x0DCA, 0x0DCA),
    (0x0DD2, 0x0DD4),
    (0x0E31, 0x0E31),
    (0x0E34, 0x0E3A),
    (0x0E47, 0x0E4E),
    (0x0EB1, 0x0EB1),
    (0x0EB4, 0x0EBC),
    (0x0EC8, 0x0ECE),
    (0x0F18, 0x0F19),
    (0x0F35, 0x0F35),
    (0x0F37, 0x0F37),
    (0x0F39, 0x0F39),
    (0x0F71, 0x0F7E),
    (0x0F80, 0x0F84),
    (0x0F86, 0x0F87),
    (0x0F8D, 0x0FBC),
    (0x102D, 0x1030),
    (0x1032, 0x1037),
    (0x1039, 0x103A),
    (0x1160, 0x11FF),
    (0x135D, 0x135F),
    (0x1712, 0x1714),
    (0x17B4, 0x17B5),
    (0x17B7, 0x17BD),
    (0x17C6, 0x17C6),
    (0x17C9, 0x17D3),
    (0x180B, 0x180F),
    (0x1AB0, 0x1AFF),
    (0x1DC0, 0x1DFF),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x20D0, 0x20F0),
    (0x2CEF, 0x2CF1),
    (0x2DE0, 0x2DFF),
    (0x302A, 0x302D),
    (0x3099, 0x309A),
    (0xA66F, 0xA672),
    (0xA674, 0xA67D),
    (0xA69E, 0xA69F),
    (0xA6F0, 0xA6F1),
    (0xA8E0, 0xA8F1),
    (0xD7B0, 0xD7FF),
    (0xFE00, 0xFE0F),
    (0xFE20, 0xFE2F),
    (0xFEFF, 0xFEFF),
    (0x1D167, 0x1D169),
    (0x1D17B, 0x1D182),
    (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0xE0100, 0xE01EF),
];

/// Широкие символы (две клетки): классы W и F из `EastAsianWidth.txt` —
/// иероглифы, кана, хангыль, полноширинные формы и эмодзи с
/// «картиночным» представлением по умолчанию.
pub const WIDE: &[(u32, u32)] = &[
    (0x1100, 0x115F),
    (0x231A, 0x231B),
    (0x2329, 0x232A),
    (0x23E9, 0x23EC),
    (0x23F0, 0x23F0),
    (0x23F3, 0x23F3),
    (0x25FD, 0x25FE),
    (0x2614, 0x2615),
    (0x2648, 0x2653),
    (0x267F, 0x267F),
    (0x2693, 0x2693),
    (0x26A1, 0x26A1),
    (0x26AA, 0x26AB),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26CE, 0x26CE),
    (0x26D4, 0x26D4),
    (0x26EA, 0x26EA),
    (0x26F2, 0x26F3),
    (0x26F5, 0x26F5),
    (0x26FA, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2705, 0x2705),
    (0x270A, 0x270B),
    (0x2728, 0x2728),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2795, 0x2797),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x2FF0, 0x3029),
    (0x302E, 0x303E),
    (0x3041, 0x3096),
    (0x309B, 0x30FF),
    (0x3105, 0x312F),
    (0x3131, 0x318E),
    (0x3190, 0x31E3),
    (0x31EF, 0x321E),
    (0x3220, 0x3247),
    (0x3250, 0x4DBF),
    (0x4E00, 0xA48C),
    (0xA490, 0xA4C6),
    (0xA960, 0xA97C),
    (0xAC00, 0xD7A3),
    (0xF900, 0xFAFF),
    (0xFE10, 0xFE19),
    (0xFE30, 0xFE52),
    (0xFE54, 0xFE66),
    (0xFE68, 0xFE6B),
    (0xFF01, 0xFF60),
    (0xFFE0, 0xFFE6),
    (0x16FE0, 0x16FE4),
    (0x16FF0, 0x16FF1),
    (0x17000, 0x187F7),
    (0x18800, 0x18CD5),
    (0x18D00, 0x18D08),
    (0x1AFF0, 0x1AFF3),
    (0x1AFF5, 0x1AFFB),
    (0x1AFFD, 0x1AFFE),
    (0x1B000, 0x1B122),
    (0x1B132, 0x1B132),
    (0x1B150, 0x1B152),
    (0x1B155, 0x1B155),
    (0x1B164, 0x1B167),
    (0x1B170, 0x1B2FB),
    (0x1F004, 0x1F004),
    (0x1F0CF, 0x1F0CF),
    (0x1F18E, 0x1F18E),
    (0x1F191, 0x1F19A),
    (0x1F200, 0x1F202),
    (0x1F210, 0x1F23B),
    (0x1F240, 0x1F248),
    (0x1F250, 0x1F251),
    (0x1F260, 0x1F265),
    (0x1F300, 0x1F320),
    (0x1F32D, 0x1F335),
    (0x1F337, 0x1F37C),
    (0x1F37E, 0x1F393),
    (0x1F3A0, 0x1F3CA),
    (0x1F3CF, 0x1F3D3),
    (0x1F3E0, 0x1F3F0),
    (0x1F3F4, 0x1F3F4),
    (0x1F3F8, 0x1F43E),
    (0x1F440, 0x1F440),
    (0x1F442, 0x1F4FC),
    (0x1F4FF, 0x1F53D),
    (0x1F54B, 0x1F54E),
    (0x1F550, 0x1F567),
    (0x1F57A, 0x1F57A),
    (0x1F595, 0x1F596),
    (0x1F5A4, 0x1F5A4),
    (0x1F5FB, 0x1F64F),
    (0x1F680, 0x1F6C5),
    (0x1F6CC, 0x1F6CC),
    (0x1F6D0, 0x1F6D2),
    (0x1F6D5, 0x1F6D7),
    (0x1F6DC, 0x1F6DF),
    (0x1F6EB, 0x1F6EC),
    (0x1F6F4, 0x1F6FC),
    (0x1F7E0, 0x1F7EB),
    (0x1F7F0, 0x1F7F0),
    (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945),
    (0x1F947, 0x1F9FF),
    (0x1FA70, 0x1FA7C),
    (0x1FA80, 0x1FA88),
    (0x1FA90, 0x1FABD),
    (0x1FABF, 0x1FAC5),
    (0x1FACE, 0x1FADB),
    (0x1FAE0, 0x1FAE8),
    (0x1FAF0, 0x1FAF8),
    (0x20000, 0x2FFFD),
    (0x30000, 0x3FFFD),
];

/// Ширина строки на экране (аналог `strwidth()`).
pub fn str_width(s: &str) -> usize {
    // Чистый ASCII: каждая графема — один байт (кроме CR LF, ширина 0),
    // печатные символы шириной 1, управляющие — 0. Без сегментации.
    if s.is_ascii() {
        return s.bytes().filter(|b| (0x20..0x7f).contains(b)).count();
    }
    graphemes(s).map(grapheme_width).sum()
}

/// Ширина «C-строки» без тильд (аналог `cstrlen()`).
/// `"~O~pen"` → 4.
pub fn cstr_width(s: &str) -> usize {
    str_width(&strip_tildes(s))
}

/// Горячая клавиша C-строки — первый символ после `~`, в верхнем регистре
/// (аналог `hotKey()`). `"E~x~it"` → `Some('X')`.
pub fn hotkey(s: &str) -> Option<char> {
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '~' {
            return it.next().map(to_upper);
        }
    }
    None
}

/// Перевод символа в верхний регистр (с поддержкой кириллицы).
pub fn to_upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

/// Пары «латинская буква — русская буква на той же клавише» (US QWERTY и
/// русская раскладка ЙЦУКЕН).
const JCUKEN: [(char, char); 33] = [
    ('Q', 'Й'),
    ('W', 'Ц'),
    ('E', 'У'),
    ('R', 'К'),
    ('T', 'Е'),
    ('Y', 'Н'),
    ('U', 'Г'),
    ('I', 'Ш'),
    ('O', 'Щ'),
    ('P', 'З'),
    ('[', 'Х'),
    (']', 'Ъ'),
    ('A', 'Ф'),
    ('S', 'Ы'),
    ('D', 'В'),
    ('F', 'А'),
    ('G', 'П'),
    ('H', 'Р'),
    ('J', 'О'),
    ('K', 'Л'),
    ('L', 'Д'),
    (';', 'Ж'),
    ('\'', 'Э'),
    ('Z', 'Я'),
    ('X', 'Ч'),
    ('C', 'С'),
    ('V', 'М'),
    ('B', 'И'),
    ('N', 'Т'),
    ('M', 'Ь'),
    (',', 'Б'),
    ('.', 'Ю'),
    ('`', 'Ё'),
];

/// Совпадает ли нажатая буква с горячей буквой без учёта регистра и
/// раскладки: Alt+буква в Windows приходит латинской (по коду клавиши), а
/// горячая буква может быть русской — `A` подходит к `Ф`, и наоборот.
pub fn same_hotkey(pressed: char, hot: char) -> bool {
    let (p, h) = (to_upper(pressed), to_upper(hot));
    p == h || JCUKEN.iter().any(|&(l, r)| (p == l && h == r) || (p == r && h == l))
}

/// Буква на той же клавише в другой раскладке (QWERTY ↔ ЙЦУКЕН) с тем же
/// регистром: `'s'` → `'ы'`, `'Ы'` → `'S'`. Остальные символы — как есть.
/// Нужна, чтобы поиск находил «Sort», даже если набрано «ыщкт» (забыли
/// переключить раскладку).
pub fn swap_layout(c: char) -> char {
    let up = to_upper(c);
    let lower = up != c;
    let Some(m) = JCUKEN.iter().find_map(|&(l, r)| {
        if up == l {
            Some(r)
        } else if up == r {
            Some(l)
        } else {
            None
        }
    }) else {
        return c;
    };
    if lower {
        m.to_lowercase().next().unwrap_or(m)
    } else {
        m
    }
}

/// Убирает тильды из C-строки: `"~F~ile"` → `"File"`.
pub fn strip_tildes(s: &str) -> String {
    s.chars().filter(|&c| c != '~').collect()
}

/// Обрезает строку так, чтобы её экранная ширина не превышала `max`.
pub fn truncate_width(s: &str, max: usize) -> &str {
    let mut w = 0;
    let mut i = 0;
    for cluster in graphemes(s) {
        let cw = grapheme_width(cluster);
        if w + cw > max {
            return &s[..i];
        }
        w += cw;
        i += cluster.len();
    }
    s
}

/// Разбивает текст на строки по ширине `width` с переносом по словам.
/// Используется в [`crate::StaticText`] (аналог логики `TStaticText::draw`).
/// Символ `\x03` в начале строки (как в оригинале) означает центрирование —
/// это обрабатывается вызывающим кодом.
pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    if width == 0 {
        return lines;
    }
    for para in text.split('\n') {
        let mut line = String::new();
        let mut line_w = 0;
        for word in para.split(' ') {
            let ww = str_width(word);
            // Слово не помещается в текущую строку — переносим.
            if line_w > 0 && line_w + 1 + ww > width {
                lines.push(std::mem::take(&mut line));
                line_w = 0;
            }
            if line_w > 0 {
                line.push(' ');
                line_w += 1;
            }
            // Очень длинное слово режем принудительно.
            let mut rest = word;
            while line_w == 0 && str_width(rest) > width {
                let head = truncate_width(rest, width);
                if head.is_empty() {
                    break;
                }
                lines.push(head.to_string());
                rest = &rest[head.len()..];
            }
            line.push_str(rest);
            line_w += str_width(rest);
        }
        lines.push(line);
    }
    lines
}

// ----------------------------------------------------------------------
// Поля фиксированной ширины (общие для таблицы и файловой панели)
// ----------------------------------------------------------------------

/// Текст ровно в `w` ячеек экрана: короткий дополняется пробелами по
/// правилу `align`, длинный обрезается с «…» в конце (и, если обрезка
/// пришлась на половину широкого символа, добивается пробелом).
pub(crate) fn fit_width(s: &str, w: usize, align: crate::widgets::Align) -> String {
    use crate::widgets::Align;
    let sw = str_width(s);
    if sw > w {
        if w == 0 {
            return String::new();
        }
        let mut out = String::new();
        let mut used = 0;
        for cluster in graphemes(s) {
            let cw = grapheme_width(cluster);
            if used + cw > w - 1 {
                break;
            }
            out.push_str(cluster);
            used += cw;
        }
        out.push('…');
        out.extend(std::iter::repeat_n(' ', w - used - 1));
        return out;
    }
    let pad = w - sw;
    let (l, r) = match align {
        Align::Left => (0, pad),
        Align::Right => (pad, 0),
        Align::Center => (pad / 2, pad - pad / 2),
    };
    format!("{}{}{}", " ".repeat(l), s, " ".repeat(r))
}

/// Текст по центру поля в `w` ячеек (длинный обрезается с «…»).
pub(crate) fn center_width(s: &str, w: usize) -> String {
    fit_width(s, w, crate::widgets::Align::Center)
}

/// Путь, обрезанный слева до `w` ячеек: `…/long/path`. Короткий путь
/// возвращается как есть (без дополнения пробелами).
pub(crate) fn fit_path_left(s: &str, w: usize) -> String {
    if str_width(s) <= w {
        return s.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut used = 1;
    let mut start = chars.len();
    while start > 0 && used + char_width(chars[start - 1]) <= w {
        start -= 1;
        used += char_width(chars[start]);
    }
    format!("…{}", chars[start..].iter().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cstr() {
        assert_eq!(cstr_width("~O~pen"), 4);
        assert_eq!(hotkey("E~x~it"), Some('X'));
        assert_eq!(hotkey("Файл"), None);
        assert_eq!(hotkey("~ф~айл"), Some('Ф'));
    }

    #[test]
    fn widths() {
        assert_eq!(str_width("abc"), 3);
        assert_eq!(str_width("Привет"), 6);
        assert_eq!(str_width("日本"), 4);
    }

    #[test]
    fn width_tables() {
        for (name, t) in [("ZERO_WIDTH", ZERO_WIDTH), ("WIDE", WIDE)] {
            for w in t.windows(2) {
                assert!(w[0].0 <= w[0].1 && w[0].1 < w[1].0, "{name}: {:X?} и {:X?}", w[0], w[1]);
            }
        }
        // Широкие: CJK, кана, хангыль, полноширинные формы, эмодзи.
        for c in ['中', 'あ', 'カ', '한', 'Ａ', '　', '🙂', '🚀', '⌚', '✅', '🤖', '𠀀'] {
            assert_eq!(char_width(c), 2, "{c} U+{:04X}", c as u32);
        }
        // Обычные: латиница, кириллица, псевдографика и символы без
        // «картиночного» представления по умолчанию.
        for c in ['a', 'Я', 'é', '─', '╬', '█', '☀', '✓', '→', '€', '½', '🌡'] {
            assert_eq!(char_width(c), 1, "{c} U+{:04X}", c as u32);
        }
        // Нулевая ширина: комбинирующие знаки, ZWJ, BOM, селекторы вариантов.
        for c in ['\u{0301}', '\u{064E}', '\u{0E31}', '\u{0941}', '\u{200D}', '\u{FEFF}', '\u{FE0F}', '\u{E0100}'] {
            assert_eq!(char_width(c), 0, "U+{:04X}", c as u32);
        }
        // «е» + комбинирующее ударение — одна клетка.
        assert_eq!(str_width("е\u{0301}"), 1);
    }

    #[test]
    fn ascii_str_width_matches_graphemes() {
        // Быстрый путь для ASCII сверяется с общим: все строки из 1–2
        // символов и тройки с управляющими символами, CR, LF и DEL.
        let slow = |s: &str| graphemes(s).map(grapheme_width).sum::<usize>();
        let mut s = String::new();
        for a in 0..128u8 {
            for b in 0..128u8 {
                s.clear();
                s.push(a as char);
                assert_eq!(str_width(&s), slow(&s), "{a}");
                s.push(b as char);
                assert_eq!(str_width(&s), slow(&s), "{a} {b}");
                for c in [0u8, 9, 10, 13, 32, 97, 126, 127] {
                    s.truncate(2);
                    s.push(c as char);
                    assert_eq!(str_width(&s), slow(&s), "{a} {b} {c}");
                }
            }
        }
        assert_eq!(str_width("a\r\nb"), 2);
    }

    #[test]
    fn wrap() {
        let l = wrap_text("один два три четыре", 9);
        assert_eq!(l, vec!["один два", "три", "четыре"]);
    }

    #[test]
    fn fixed_width_fields() {
        use crate::widgets::Align;
        assert_eq!(fit_width("abc", 5, Align::Left), "abc  ");
        assert_eq!(fit_width("abc", 5, Align::Right), "  abc");
        assert_eq!(fit_width("abc", 5, Align::Center), " abc ");
        assert_eq!(fit_width("abcdef", 4, Align::Left), "abc…");
        assert_eq!(fit_width("abcdef", 0, Align::Left), "");
        assert_eq!(str_width(&fit_width("日本語テキスト", 6, Align::Left)), 6);
        assert_eq!(fit_width("日本語", 4, Align::Left), "日… ");
        assert_eq!(center_width("Имя", 7), "  Имя  ");
        assert_eq!(center_width("Длинное", 4), "Дли…");
        assert_eq!(fit_path_left("/very/long/path/name", 10), "…path/name");
        assert_eq!(fit_path_left("/short", 10), "/short");
    }
}

#[cfg(test)]
mod hotkey_layout_tests {
    use super::*;

    #[test]
    fn layout_insensitive() {
        assert!(same_hotkey('a', 'Ф'));
        assert!(same_hotkey('ф', 'A'));
        assert!(same_hotkey('ф', 'ф'));
        assert!(!same_hotkey('a', 'П'));
    }
}
