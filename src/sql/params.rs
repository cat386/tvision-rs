//! Параметры запроса: `?`, `?2`, `:имя`, `@имя`, `$имя` в тексте SQL
//! переписываются в заполнители драйвера (`?` у SQLite, `$1` у PostgreSQL),
//! а значения выстраиваются в нужном порядке.
//!
//! Кавычки (`'…'`, `"…"`, `` `…` ``, `[…]`) и комментарии (`--`, `/* */`)
//! пропускаются: `':x'` в строке — не параметр. `::` (приведение типа в
//! PostgreSQL) — тоже не параметр.

use crate::sql::error::{Result, SqlError};
use crate::sql::value::SqlValue;

#[derive(Debug, PartialEq)]
enum Piece {
    Text(String),
    /// `?` — следующий по порядку.
    Next,
    /// `?N` или `$N` — номер с 1.
    Numbered(usize),
    Named(String),
}

fn is_name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn parse(sql: &str) -> Vec<Piece> {
    let chars: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let flush = |text: &mut String, out: &mut Vec<Piece>| {
        if !text.is_empty() {
            out.push(Piece::Text(std::mem::take(text)));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\'' | '"' | '`' | '[' => {
                let close = if c == '[' { ']' } else { c };
                text.push(c);
                i += 1;
                while i < chars.len() {
                    text.push(chars[i]);
                    i += 1;
                    if chars[i - 1] == close {
                        // Удвоенная кавычка внутри строки — не конец.
                        if close != ']' && chars.get(i) == Some(&close) {
                            text.push(close);
                            i += 1;
                            continue;
                        }
                        break;
                    }
                }
            }
            '-' if next == Some('-') => {
                while i < chars.len() && chars[i] != '\n' {
                    text.push(chars[i]);
                    i += 1;
                }
            }
            '/' if next == Some('*') => {
                text.push_str("/*");
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    text.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    text.push_str("*/");
                    i += 2;
                }
            }
            ':' if next == Some(':') => {
                text.push_str("::");
                i += 2;
            }
            '?' => {
                flush(&mut text, &mut out);
                i += 1;
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i > start {
                    let n: String = chars[start..i].iter().collect();
                    out.push(Piece::Numbered(n.parse().unwrap_or(0)));
                } else {
                    out.push(Piece::Next);
                }
            }
            '$' if next.is_some_and(|n| n.is_ascii_digit()) => {
                flush(&mut text, &mut out);
                i += 1;
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let n: String = chars[start..i].iter().collect();
                out.push(Piece::Numbered(n.parse().unwrap_or(0)));
            }
            ':' | '@' | '$' if next.is_some_and(is_name_start) => {
                flush(&mut text, &mut out);
                i += 1;
                let start = i;
                while i < chars.len() && is_name_char(chars[i]) {
                    i += 1;
                }
                out.push(Piece::Named(chars[start..i].iter().collect()));
            }
            _ => {
                text.push(c);
                i += 1;
            }
        }
    }
    flush(&mut text, &mut out);
    out
}

/// Подставить заполнители драйвера и собрать значения по порядку.
///
/// `placeholder(n)` — заполнитель для n-го (с 1) значения в итоговом
/// списке. Каждое вхождение параметра получает свой заполнитель (так
/// одинаково работают и SQLite, и PostgreSQL).
pub fn bind(
    sql: &str,
    positional: &[SqlValue],
    named: &[(String, SqlValue)],
    placeholder: &dyn Fn(usize) -> String,
) -> Result<(String, Vec<SqlValue>)> {
    let mut out = String::with_capacity(sql.len());
    let mut values = Vec::new();
    let mut next = 0usize;
    let mut used_pos = vec![false; positional.len()];
    let mut used_named = vec![false; named.len()];
    for p in parse(sql) {
        let v = match p {
            Piece::Text(t) => {
                out.push_str(&t);
                continue;
            }
            Piece::Next => {
                let v = positional.get(next).ok_or_else(|| SqlError::usage(format!("в запросе больше «?», чем значений ({})", positional.len())))?;
                used_pos[next] = true;
                next += 1;
                v.clone()
            }
            Piece::Numbered(n) => {
                let v = n
                    .checked_sub(1)
                    .and_then(|i| positional.get(i))
                    .ok_or_else(|| SqlError::usage(format!("параметр №{n}: значений всего {}", positional.len())))?;
                used_pos[n - 1] = true;
                v.clone()
            }
            Piece::Named(name) => {
                let i = named.iter().position(|(k, _)| *k == name).ok_or_else(|| SqlError::usage(format!("не задано значение параметра :{name}")))?;
                used_named[i] = true;
                named[i].1.clone()
            }
        };
        values.push(v);
        out.push_str(&placeholder(values.len()));
    }
    if let Some(i) = used_pos.iter().position(|u| !u) {
        return Err(SqlError::usage(format!("значение №{} не использовано: в запросе меньше параметров", i + 1)));
    }
    if let Some(i) = used_named.iter().position(|u| !u) {
        return Err(SqlError::usage(format!("параметра :{} нет в запросе", named[i].0)));
    }
    Ok((out, values))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: usize) -> String {
        let _ = n;
        "?".into()
    }

    fn pg(n: usize) -> String {
        format!("${n}")
    }

    #[test]
    fn named_and_positional() {
        let named = vec![("name".to_string(), SqlValue::Text("Аня".into())), ("id".to_string(), SqlValue::Int(7))];
        let (sql, v) = bind("UPDATE t SET name = :name WHERE id = :id OR parent = :id", &[], &named, &pg).unwrap();
        assert_eq!(sql, "UPDATE t SET name = $1 WHERE id = $2 OR parent = $3");
        assert_eq!(v, vec![SqlValue::Text("Аня".into()), SqlValue::Int(7), SqlValue::Int(7)]);
        let (sql, v) = bind("SELECT ?, ?2, ?1", &[SqlValue::Int(1), SqlValue::Int(2)], &[], &q).unwrap();
        assert_eq!(sql, "SELECT ?, ?, ?");
        assert_eq!(v, vec![SqlValue::Int(1), SqlValue::Int(2), SqlValue::Int(1)]);
    }

    #[test]
    fn quotes_comments_and_casts_are_not_params() {
        let sql = "SELECT ':a', \"?\", [x:y], 'it''s :b' -- :c ?\n, /* :d */ x::text, $1 FROM t";
        let (out, v) = bind(sql, &[SqlValue::Int(5)], &[], &q).unwrap();
        assert_eq!(out, sql.replace("$1", "?"));
        assert_eq!(v, vec![SqlValue::Int(5)]);
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(bind("SELECT ?", &[], &[], &q).unwrap_err().message.contains("больше «?»"));
        assert!(bind("SELECT 1", &[SqlValue::Int(1)], &[], &q).unwrap_err().message.contains("не использовано"));
        assert!(bind("SELECT :a", &[], &[], &q).unwrap_err().message.contains(":a"));
        assert!(bind("SELECT 1", &[], &[("a".into(), SqlValue::Null)], &q).unwrap_err().message.contains("нет в запросе"));
    }
}
