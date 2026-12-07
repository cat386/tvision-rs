//! Лексическая подсветка Rust; не парсер и не замена rustc/LSP.

use super::{HighlightLine, SyntaxHighlighter, SyntaxKind, SyntaxSpan};

const RAW: u32 = 1 << 31;
const STRING: u32 = 1 << 30;

/// Подсветка ключевых слов, типов, чисел, литералов и вложенных комментариев.
/// Сохраняет между строками комментарии, обычные и raw-строки.
#[derive(Clone, Copy, Debug, Default)]
pub struct RustHighlighter;

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn block(chars: &[char], i: &mut usize, state: &mut u32) {
    while *i < chars.len() {
        if chars[*i..].starts_with(&['/', '*']) {
            *state = state.saturating_add(1).min(STRING - 1);
            *i += 2;
        } else if chars[*i..].starts_with(&['*', '/']) {
            *state -= 1;
            *i += 2;
            if *state == 0 {
                break;
            }
        } else {
            *i += 1;
        }
    }
}

fn string(chars: &[char], i: &mut usize, state: &mut u32) {
    while *i < chars.len() {
        let c = chars[*i];
        *i += 1;
        if *state & RAW != 0 {
            let hashes = (*state & !RAW) as usize;
            if c == '"' && chars.get(*i..*i + hashes).is_some_and(|s| s.iter().all(|&c| c == '#')) {
                *i += hashes;
                *state = 0;
                break;
            }
        } else if c == '\\' {
            *i = (*i + 1).min(chars.len());
        } else if c == '"' {
            *state = 0;
            break;
        }
    }
}

fn raw_start(chars: &[char], i: usize) -> Option<(usize, u32)> {
    let mut j = i;
    if matches!(chars.get(j), Some('b' | 'c')) {
        j += 1;
    }
    if chars.get(j) != Some(&'r') {
        return None;
    }
    j += 1;
    let start = j;
    while chars.get(j) == Some(&'#') {
        j += 1;
    }
    (j - start < 256 && chars.get(j) == Some(&'"')).then_some((j + 1, RAW | (j - start) as u32))
}

fn char_end(chars: &[char], i: usize) -> Option<usize> {
    let mut j = i + 1;
    if chars.get(j) == Some(&'\\') {
        j += 1;
        match chars.get(j)? {
            'u' if chars.get(j + 1) == Some(&'{') => {
                j += 2;
                while chars.get(j).is_some_and(|&c| c.is_ascii_hexdigit() || c == '_') {
                    j += 1;
                }
                if chars.get(j) != Some(&'}') {
                    return None;
                }
                j += 1;
            }
            'x' => {
                j += 3;
            }
            _ => {
                j += 1;
            }
        }
    } else {
        j += 1;
    }
    (chars.get(j) == Some(&'\'')).then_some(j + 1)
}

impl SyntaxHighlighter for RustHighlighter {
    fn highlight_line(&self, line: &str, mut state: u32) -> HighlightLine {
        let chars: Vec<_> = line.chars().collect();
        let mut spans = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let start = i;
            let kind = if state != 0 {
                if state & (RAW | STRING) != 0 {
                    string(&chars, &mut i, &mut state);
                    SyntaxKind::String
                } else {
                    block(&chars, &mut i, &mut state);
                    SyntaxKind::Comment
                }
            } else if chars[i..].starts_with(&['/', '/']) {
                i = chars.len();
                SyntaxKind::Comment
            } else if chars[i..].starts_with(&['/', '*']) {
                state = 1;
                i += 2;
                block(&chars, &mut i, &mut state);
                SyntaxKind::Comment
            } else if let Some((end, raw_state)) = raw_start(&chars, i) {
                i = end;
                state = raw_state;
                string(&chars, &mut i, &mut state);
                SyntaxKind::String
            } else if chars[i] == '"' || (matches!(chars[i], 'b' | 'c') && chars.get(i + 1) == Some(&'"')) {
                i += if chars[i] == '"' { 1 } else { 2 };
                state = STRING;
                string(&chars, &mut i, &mut state);
                SyntaxKind::String
            } else if chars[i] == '\'' && char_end(&chars, i).is_some() {
                i = char_end(&chars, i).unwrap();
                SyntaxKind::String
            } else if chars[i].is_ascii_digit() {
                i += 1;
                while i < chars.len()
                    && (ident(chars[i])
                        || (chars[i] == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
                        || (matches!(chars[i], '+' | '-') && matches!(chars[i - 1], 'e' | 'E')))
                {
                    i += 1;
                }
                SyntaxKind::Number
            } else if ident(chars[i]) {
                let raw_ident = chars[i..].starts_with(&['r', '#']);
                if raw_ident {
                    i += 2;
                }
                i += 1;
                while i < chars.len() && ident(chars[i]) {
                    i += 1;
                }
                let word: String = chars[start..i.min(chars.len())].iter().collect();
                if !raw_ident
                    && matches!(
                        word.as_str(),
                        "as" | "async"
                            | "await"
                            | "break"
                            | "const"
                            | "continue"
                            | "crate"
                            | "dyn"
                            | "else"
                            | "enum"
                            | "extern"
                            | "false"
                            | "fn"
                            | "for"
                            | "if"
                            | "impl"
                            | "in"
                            | "let"
                            | "loop"
                            | "match"
                            | "mod"
                            | "move"
                            | "mut"
                            | "pub"
                            | "ref"
                            | "return"
                            | "self"
                            | "Self"
                            | "static"
                            | "struct"
                            | "super"
                            | "trait"
                            | "true"
                            | "type"
                            | "unsafe"
                            | "use"
                            | "where"
                            | "while"
                    )
                {
                    SyntaxKind::Keyword
                } else if !raw_ident
                    && (chars[start].is_uppercase()
                        || matches!(
                            word.as_str(),
                            "bool"
                                | "char"
                                | "str"
                                | "usize"
                                | "isize"
                                | "u8"
                                | "u16"
                                | "u32"
                                | "u64"
                                | "u128"
                                | "i8"
                                | "i16"
                                | "i32"
                                | "i64"
                                | "i128"
                                | "f32"
                                | "f64"
                        ))
                {
                    SyntaxKind::Type
                } else {
                    continue;
                }
            } else {
                i += 1;
                if chars[start].is_ascii_punctuation() {
                    SyntaxKind::Punctuation
                } else {
                    continue;
                }
            };
            spans.push(SyntaxSpan { start, end: i, kind });
        }
        HighlightLine { spans, state }
    }
}
