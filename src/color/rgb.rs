//! Расширенная упаковка Attr: каналы по 24 бита, признаки типа и стили.
//! Прежние BIOS/xterm Attr сохраняют точные числовые значения до 32 бит.

use super::Attr;

const EXTENDED: Attr = 1 << 63;
const FG_RGB: Attr = 1 << 48;
const BG_RGB: Attr = 1 << 49;
pub(super) const FG_INDEX: Attr = 1 << 50;
pub(super) const BG_INDEX: Attr = 1 << 51;
const MASK: Attr = 0xFFFFFF;

pub(super) const fn is_extended(a: Attr) -> bool {
    a & EXTENDED != 0
}
pub(super) const fn fg(a: Attr) -> u32 {
    (a & MASK) as u32
}
pub(super) const fn bg(a: Attr) -> u32 {
    ((a >> 24) & MASK) as u32
}

const fn extended(a: Attr) -> Attr {
    if is_extended(a) {
        return a;
    }
    let fi = a & super::FG_256 != 0;
    let bi = a & super::BG_256 != 0;
    let f = if fi { (a >> 8) & 255 } else { a & 15 };
    let b = if bi { (a >> 16) & 255 } else { (a >> 4) & 15 };
    EXTENDED | f | (b << 24) | (if fi { FG_INDEX } else { 0 }) | (if bi { BG_INDEX } else { 0 }) | (a & super::TEXT_STYLES)
}

pub(super) const fn set_fg(a: Attr, value: u32, flag: Attr) -> Attr {
    compact((extended(a) & !MASK & !FG_RGB & !FG_INDEX) | (value as Attr & MASK) | flag)
}
pub(super) const fn set_bg(a: Attr, value: u32, flag: Attr) -> Attr {
    compact((extended(a) & !(MASK << 24) & !BG_RGB & !BG_INDEX) | ((value as Attr & MASK) << 24) | flag)
}

const fn compact(a: Attr) -> Attr {
    if a & (FG_RGB | BG_RGB) != 0 {
        return a;
    }
    let f = fg(a) as u8;
    let b = bg(a) as u8;
    let result = if a & FG_INDEX != 0 { super::with_fg256(0, f) } else { super::with_fore(0, f) };
    let result = if a & BG_INDEX != 0 { super::with_bg256(result, b) } else { super::with_back(result, b) };
    result | (a & super::TEXT_STYLES)
}

pub const fn is_fg_rgb(a: Attr) -> bool {
    is_extended(a) && a & FG_RGB != 0
}
pub const fn is_bg_rgb(a: Attr) -> bool {
    is_extended(a) && a & BG_RGB != 0
}

/// Установить точный RGB текста (0xRRGGBB), сохранив фон и стили.
pub const fn with_fg_rgb(a: Attr, value: u32) -> Attr {
    set_fg(a, value, FG_RGB)
}
/// Установить точный RGB фона (0xRRGGBB), сохранив текст и стили.
pub const fn with_bg_rgb(a: Attr, value: u32) -> Attr {
    set_bg(a, value, BG_RGB)
}
/// Атрибут из двух RGB 0xRRGGBB, без квантования в палитру.
pub const fn rgb(fg: u32, bg: u32) -> Attr {
    with_bg_rgb(with_fg_rgb(0, fg), bg)
}
