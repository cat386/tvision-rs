use crate::{Key, KeyEvent};

/// Клавиша в стандартном xterm/VT виде; application_cursor меняет стрелки
/// без модификаторов на SS3. Неизвестные F-клавиши возвращают пустой Vec.
pub fn encode_key(event: KeyEvent, application_cursor: bool) -> Vec<u8> {
    let mods = event.mods;
    let modifier = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    match event.key {
        Key::Char(c) => {
            let mut out = Vec::new();
            if mods.alt {
                out.push(0x1b);
            }
            let c = if mods.ctrl {
                match c.to_ascii_uppercase() {
                    '@'..='_' => (c.to_ascii_uppercase() as u8 & 31) as char,
                    ' ' | '2' => '\0',
                    '?' | '8' => '\x7f',
                    _ => c,
                }
            } else {
                c
            };
            let mut bytes = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut bytes).as_bytes());
            out
        }
        Key::Esc => vec![0x1b],
        Key::Enter => {
            if mods.alt {
                b"\x1b\r".to_vec()
            } else {
                b"\r".to_vec()
            }
        }
        Key::Backspace => {
            if mods.alt {
                b"\x1b\x7f".to_vec()
            } else {
                vec![127]
            }
        }
        Key::Tab if mods.shift => b"\x1b[Z".to_vec(),
        Key::Tab => vec![b'\t'],
        Key::BackTab => b"\x1b[Z".to_vec(),
        Key::Up | Key::Down | Key::Right | Key::Left | Key::Home | Key::End => {
            let letter = match event.key {
                Key::Up => 'A',
                Key::Down => 'B',
                Key::Right => 'C',
                Key::Left => 'D',
                Key::Home => 'H',
                _ => 'F',
            };
            if modifier > 1 {
                format!("\x1b[1;{modifier}{letter}").into_bytes()
            } else {
                format!("\x1b{}{letter}", if application_cursor { 'O' } else { '[' }).into_bytes()
            }
        }
        Key::F(n @ 1..=4) => {
            let c = (b'P' + n - 1) as char;
            if modifier > 1 {
                format!("\x1b[1;{modifier}{c}").into_bytes()
            } else {
                format!("\x1bO{c}").into_bytes()
            }
        }
        key => {
            let n = match key {
                Key::Ins => 2,
                Key::Del => 3,
                Key::PgUp => 5,
                Key::PgDn => 6,
                Key::F(n @ 5..=12) => [15, 17, 18, 19, 20, 21, 23, 24][n as usize - 5],
                _ => return Vec::new(),
            };
            if modifier > 1 {
                format!("\x1b[{n};{modifier}~").into_bytes()
            } else {
                format!("\x1b[{n}~").into_bytes()
            }
        }
    }
}
