//! Случайные («фаззинг») тесты разборщиков внешнего ввода: управляющих
//! последовательностей терминала, JSON, файлов настроек и тем.
//!
//! Без внешних зависимостей (`cargo-fuzz` требует nightly и libFuzzer):
//! простой генератор xorshift с фиксированным зерном, поэтому прогон
//! детерминирован и укладывается в доли секунды в обычном `cargo test`.
//! Входы строятся из «интересных» кусков (ESC, `[`, цифры, `;`, `<`, части
//! UTF-8, скобки и кавычки JSON), а не из равномерного шума — так чаще
//! попадаются почти правильные последовательности, где и живут ошибки.
//!
//! Проверяется, что разборщик не паникует, не зацикливается и всегда
//! продвигается вперёд.

#![cfg(test)]

use crate::platform::ansi::{InputParser, Parsed};

/// Во сколько раз увеличить число итераций: `TVISION_FUZZ=100 cargo test fuzz`
/// для долгого прогона (по умолчанию 1 — быстрый прогон в обычных тестах).
fn scale() -> usize {
    std::env::var("TVISION_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(1).max(1)
}

/// Генератор xorshift64*.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Случайная последовательность из кусков `parts` и отдельных байтов.
fn build(rng: &mut Rng, parts: &[&[u8]], max_parts: usize) -> Vec<u8> {
    let n = rng.below(max_parts) + 1;
    let mut v = Vec::new();
    for _ in 0..n {
        if rng.below(5) == 0 {
            v.push(rng.next() as u8);
        } else {
            // Явный тип: Rust 1.90 (MSRV) не выводит его через `pick`.
            v.extend_from_slice(rng.pick::<&[u8]>(parts));
        }
    }
    v
}

const ANSI_PARTS: &[&[u8]] = &[
    b"\x1b",
    b"[",
    b"O",
    b"<",
    b"M",
    b"m",
    b"~",
    b";",
    b"0",
    b"1",
    b"2",
    b"5",
    b"9",
    b"35",
    b"65",
    b"200",
    b"999999999999",
    b"A",
    b"B",
    b"Z",
    b"P",
    b"\x1b[",
    b"\x1b[<",
    b"\x1b[M",
    b"\x1bO",
    b"\x1b[1;5",
    b"\x1b[200~",
    b"\x1b[201~",
    b"\x7f",
    b"\r",
    b"\t",
    b"a",
    "я".as_bytes(),
    "日".as_bytes(),
    "🙂".as_bytes(),
    b"\xd0",
    b"\xf0\x9f",
    b"\xff",
    b"\x00",
];

#[test]
fn ansi_input_parser_never_panics_and_progresses() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..30_000 * scale() {
        let input = build(&mut rng, ANSI_PARTS, 12);
        let mut p = InputParser::new();
        let mut buf = &input[..];
        // Каждый шаг съедает хотя бы байт — значит, шагов не больше длины.
        for _ in 0..=input.len() {
            if buf.is_empty() {
                break;
            }
            match p.parse(buf) {
                Parsed::Event(_, n) | Parsed::Skip(n) => {
                    assert!(n >= 1 && n <= buf.len(), "шаг {n} при остатке {} во входе {input:?}", buf.len());
                    buf = &buf[n..];
                }
                // Так делает терминал, когда хвост не дослан: первый байт
                // отбрасывается (или становится клавишей Esc).
                Parsed::Incomplete => buf = &buf[1..],
            }
        }
        assert!(buf.is_empty(), "разбор не продвигается: {input:?}");
    }
}

const JSON_PARTS: &[&[u8]] = &[
    b"{",
    b"}",
    b"[",
    b"]",
    b":",
    b",",
    b"\"",
    b"\\",
    b"\\u",
    b"\\uD83D",
    b"\\uDE00",
    b"\\u00",
    b"0",
    b"-",
    b"1e",
    b"1e999",
    b"1.5",
    b".",
    b"+",
    b"true",
    b"false",
    b"null",
    b"tru",
    b"\"key\"",
    b" ",
    b"\n",
    "ж".as_bytes(),
    b"\xff",
    b"/",
    b"//",
    b"/*",
    b"*/",
    b"99999999999999999999999",
];

#[test]
fn json_parser_never_panics() {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    for _ in 0..20_000 * scale() {
        let bytes = build(&mut rng, JSON_PARTS, 24);
        let text = String::from_utf8_lossy(&bytes);
        let _ = crate::json::parse_json(&text);
    }
    // Глубокая вложенность не должна переполнять стек.
    let deep = "[".repeat(100_000);
    let _ = crate::json::parse_json(&deep);
}

#[test]
fn settings_and_theme_parsers_never_panic() {
    let mut rng = Rng(0x94D0_49BB_1331_11EB);
    for _ in 0..5_000 * scale() {
        let bytes = build(&mut rng, JSON_PARTS, 24);
        let text = String::from_utf8_lossy(&bytes);
        let _ = crate::settings::Settings::parse(&text);
        let _ = crate::theme::Theme::parse(&text);
    }
}
