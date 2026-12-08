//! Имена, состояния и команды.

use super::*;

pub(super) const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
    "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async",
    "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "d",
    "w", "ui",
];

/// Годится ли для имени переменной: `snake_case`, не ключевое слово и не
/// занятые сгенерированным кодом `d`, `w`, `ui`.
/// Сколько бит на пункт у флажков с `n` состояниями и флаги `cf::*` для
/// них: 2 состояния — 1 бит, до 4 — 2, до 16 — 4, до 256 — 8.
pub fn state_bits(n: usize) -> (usize, &'static str) {
    match n {
        0..=2 => (1, "ONE_BIT"),
        3..=4 => (2, "TWO_BITS"),
        5..=16 => (4, "FOUR_BITS"),
        _ => (8, "EIGHT_BITS"),
    }
}

/// Годятся ли значки состояний для `items` пунктов: от 2 до 256 значков,
/// и все пункты помещаются в 32 бита значения.
pub fn check_states(items: usize, states: &str) -> Result<(), String> {
    let n = states.chars().count();
    if !(2..=256).contains(&n) {
        return Err("Значков состояний — от 2 до 256 (по символу на состояние).".into());
    }
    let (bits, _) = state_bits(n);
    if items * bits > 32 {
        return Err(format!("При {} состояниях пунктов — не больше {}.", n, 32 / bits));
    }
    Ok(())
}

pub fn is_ident(s: &str) -> bool {
    let mut ch = s.chars();
    matches!(ch.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !KEYWORDS.contains(&s)
        && s != "_"
}

/// Годится ли для имени типа: `CamelCase` латиницей.
pub fn is_type_name(s: &str) -> bool {
    matches!(s.chars().next(), Some(c) if c.is_ascii_uppercase()) && s.chars().all(|c| c.is_ascii_alphanumeric()) && s != "Self"
}

/// Стандартные команды кнопок: имя в файле → константа в коде и номер.
pub const BUILTIN_COMMANDS: &[(&str, &str, u16)] = &[
    ("OK", "cm::OK", tvision::cm::OK),
    ("CANCEL", "cm::CANCEL", tvision::cm::CANCEL),
    ("YES", "cm::YES", tvision::cm::YES),
    ("NO", "cm::NO", tvision::cm::NO),
    ("CLOSE", "cm::CLOSE", tvision::cm::CLOSE),
    ("HELP", "cm::HELP", tvision::cm::HELP),
];

/// Свои команды формы (`CM_…`) в порядке появления и их номера.
pub fn custom_commands(doc: &FormDoc) -> Vec<(String, u16)> {
    let mut out: Vec<(String, u16)> = Vec::new();
    for w in doc.widgets() {
        if w.kind == WidgetKind::Button
            && BUILTIN_COMMANDS.iter().all(|b| b.0 != w.command)
            && is_command_name(&w.command)
            && !out.iter().any(|c| c.0 == w.command)
        {
            let v = doc.command_base as usize + out.len();
            out.push((w.command.clone(), v.min(255) as u16));
        }
    }
    out
}

/// Своя команда: `CM_` и заглавные латинские буквы, цифры, `_`.
pub fn is_command_name(s: &str) -> bool {
    s.len() > 3 && s.starts_with("CM_") && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Номер команды кнопки.
pub fn command_value(doc: &FormDoc, cmd: &str) -> Option<u16> {
    if let Some(b) = BUILTIN_COMMANDS.iter().find(|b| b.0 == cmd) {
        return Some(b.2);
    }
    custom_commands(doc).into_iter().find(|c| c.0 == cmd).map(|c| c.1)
}
