use super::TerminalScreen;
use crate::color;

#[derive(Default)]
enum State {
    #[default]
    Ground,
    Escape,
    Charset(u8),
    Csi(Vec<u8>),
    CsiDiscard,
    String {
        osc: bool,
        escaped: bool,
    },
}
#[derive(Default)]
pub(super) struct Parser {
    state: State,
    utf8: Vec<u8>,
}
impl Parser {
    pub(super) fn feed(&mut self, screen: &mut TerminalScreen, bytes: &[u8]) {
        for &b in bytes {
            let state = std::mem::take(&mut self.state);
            self.state = match state {
                State::Ground => {
                    if b < 0x80 {
                        if !self.utf8.is_empty() {
                            screen.print('�');
                            self.utf8.clear();
                        }
                        match b {
                            0x1b => State::Escape,
                            0..=31 | 127 => {
                                screen.control(b);
                                State::Ground
                            }
                            _ => {
                                screen.print(b as char);
                                State::Ground
                            }
                        }
                    } else {
                        self.utf8.push(b);
                        match std::str::from_utf8(&self.utf8) {
                            Ok(s) => {
                                if let Some(c) = s.chars().next() {
                                    screen.print(c);
                                }
                                self.utf8.clear();
                            }
                            Err(e) if e.error_len().is_some() || self.utf8.len() >= 4 => {
                                screen.print('�');
                                self.utf8.clear();
                            }
                            Err(_) => {}
                        }
                        State::Ground
                    }
                }
                State::Escape => match b {
                    b'[' => State::Csi(Vec::new()),
                    b']' => State::String { osc: true, escaped: false },
                    b'P' | b'_' | b'^' | b'X' => State::String { osc: false, escaped: false },
                    b'(' => State::Charset(0),
                    b')' => State::Charset(1),
                    b'7' => {
                        screen.save_cursor();
                        State::Ground
                    }
                    b'8' => {
                        screen.restore_cursor();
                        State::Ground
                    }
                    b'D' => {
                        screen.line_feed();
                        State::Ground
                    }
                    b'E' => {
                        screen.control(b'\r');
                        screen.line_feed();
                        State::Ground
                    }
                    b'M' => {
                        screen.reverse_index();
                        State::Ground
                    }
                    b'c' => {
                        screen.reset();
                        State::Ground
                    }
                    0x1b => State::Escape,
                    _ => State::Ground,
                },
                State::Charset(slot) => {
                    if slot == 0 {
                        screen.g0 = b == b'0';
                    } else {
                        screen.g1 = b == b'0';
                    }
                    State::Ground
                }
                State::Csi(mut params) => {
                    if (0x40..=0x7e).contains(&b) {
                        csi(screen, &params, b);
                        State::Ground
                    } else if b == 0x1b {
                        State::Escape
                    } else if matches!(b, 0x18 | 0x1a) {
                        State::Ground
                    } else if b < 0x20 {
                        screen.control(b);
                        State::Csi(params)
                    } else if params.len() >= 128 {
                        State::CsiDiscard
                    } else {
                        params.push(b);
                        State::Csi(params)
                    }
                }
                State::CsiDiscard => {
                    if (0x40..=0x7e).contains(&b) {
                        State::Ground
                    } else if b == 0x1b {
                        State::Escape
                    } else {
                        State::CsiDiscard
                    }
                }
                State::String { osc, escaped } => {
                    if (escaped && b == b'\\') || (osc && b == 7) {
                        State::Ground
                    } else {
                        State::String { osc, escaped: b == 0x1b }
                    }
                }
            };
        }
    }
}

fn csi(s: &mut TerminalScreen, raw: &[u8], end: u8) {
    let private = raw.first() == Some(&b'?');
    let raw = if private || raw.first() == Some(&b'>') { &raw[1..] } else { raw };
    let params: Vec<usize> = raw
        .split(|&b| b == b';' || b == b':')
        .take(32)
        .map(|p| {
            p.iter().take_while(|b| b.is_ascii_digit()).fold(0usize, |n, b| n.saturating_mul(10).saturating_add((b - b'0') as usize).min(1_000_000))
        })
        .collect();
    let p = |i| params.get(i).copied().unwrap_or(0);
    let n = p(0).max(1);
    let (x, y) = (s.cursor.x as usize, s.cursor.y as usize);
    let (width, height) = (s.buffer.width, s.buffer.height);
    if private {
        if matches!(end, b'h' | b'l') {
            let on = end == b'h';
            for &mode in &params {
                match mode {
                    1 => s.app_cursor = on,
                    7 => s.wrap = on,
                    25 => s.visible_cursor = on,
                    47 | 1047 | 1049 => s.set_alternate(on),
                    2004 => s.paste = on,
                    1000 | 1002 | 1003 => {
                        if on {
                            s.mouse = mode as u16;
                        } else {
                            s.mouse = 0;
                        }
                    }
                    1006 => s.sgr_mouse = on,
                    1004 => s.focus_report = on,
                    _ => {}
                }
            }
        }
        return;
    }
    match end {
        b'A' => s.position(x, y.saturating_sub(n)),
        b'B' | b'e' => s.position(x, y.saturating_add(n)),
        b'C' | b'a' => s.position(x.saturating_add(n), y),
        b'D' => s.position(x.saturating_sub(n), y),
        b'E' => s.position(0, y.saturating_add(n)),
        b'F' => s.position(0, y.saturating_sub(n)),
        b'G' | b'`' => s.position(n - 1, y),
        b'd' => s.position(x, n - 1),
        b'H' | b'f' => s.position(p(1).max(1) - 1, n - 1),
        b's' => s.save_cursor(),
        b'u' => s.restore_cursor(),
        b'J' => match p(0) {
            0 => {
                s.erase(y, x, width);
                for row in y + 1..height {
                    s.erase(row, 0, width);
                }
            }
            1 => {
                for row in 0..y {
                    s.erase(row, 0, width);
                }
                s.erase(y, 0, x + 1);
            }
            2 => {
                for row in 0..height {
                    s.erase(row, 0, width);
                }
            }
            3 => s.clear_history(),
            _ => {}
        },
        b'K' => match p(0) {
            0 => s.erase(y, x, width),
            1 => s.erase(y, 0, x + 1),
            2 => s.erase(y, 0, width),
            _ => {}
        },
        b'X' => s.erase(y, x, x.saturating_add(n)),
        b'S' => s.scroll(true, n),
        b'T' => s.scroll(false, n),
        b'L' | b'M' if y >= s.top && y < s.bottom => {
            let top = s.top;
            s.top = y;
            s.scroll(end == b'M', n);
            s.top = top;
        }
        b'@' => s.edit_chars(true, n),
        b'P' => s.edit_chars(false, n),
        b'r' => {
            let top = p(0).max(1) - 1;
            let bottom = if p(1) == 0 { height } else { p(1).min(height) };
            if top < bottom {
                s.top = top;
                s.bottom = bottom;
                s.position(0, 0);
            }
        }
        b'm' => {
            // Двоеточия связывают подпараметры одного SGR: цветовое
            // пространство нельзя путать со следующим атрибутом после ';'.
            let mut normalized = Vec::new();
            for group in raw.split(|&b| b == b';').take(32) {
                let parts: Vec<_> = group.split(|&b| b == b':').take(32).collect();
                for (index, part) in parts.iter().enumerate() {
                    if index == 2 && parts.len() >= 6 && matches!(parts[0], b"38" | b"48") && parts[1] == b"2" {
                        continue;
                    }
                    normalized.push(
                        part.iter()
                            .take_while(|b| b.is_ascii_digit())
                            .fold(0usize, |n, b| n.saturating_mul(10).saturating_add((b - b'0') as usize).min(1_000_000)),
                    );
                }
            }
            sgr(s, &normalized);
        }
        b'n' if p(0) == 6 => s.reply(format!("\x1b[{};{}R", y + 1, x + 1).into_bytes()),
        b'n' if p(0) == 5 => s.reply(b"\x1b[0n".to_vec()),
        b'c' => s.reply(b"\x1b[?1;2c".to_vec()),
        _ => {}
    }
}

fn sgr(s: &mut TerminalScreen, params: &[usize]) {
    let mut i = 0;
    while i < params.len() {
        let p = params[i];
        match p {
            0 => {
                s.attr = 7;
                s.inverse = false;
                s.conceal = false;
            }
            1 => s.attr |= color::BOLD,
            22 => s.attr &= !color::BOLD,
            3 => s.attr |= color::ITALIC,
            23 => s.attr &= !color::ITALIC,
            4 | 21 => s.attr |= color::UNDERLINE,
            24 => s.attr &= !color::UNDERLINE,
            7 => s.inverse = true,
            27 => s.inverse = false,
            8 => s.conceal = true,
            28 => s.conceal = false,
            30..=37 => s.attr = color::with_fore(s.attr, color::ansi_to_bios((p - 30) as u8)),
            40..=47 => s.attr = color::with_back(s.attr, color::ansi_to_bios((p - 40) as u8)),
            90..=97 => s.attr = color::with_fore(s.attr, color::ansi_to_bios((p - 90 + 8) as u8)),
            100..=107 => s.attr = color::with_back(s.attr, color::ansi_to_bios((p - 100 + 8) as u8)),
            39 => s.attr = color::with_fore(s.attr, 7),
            49 => s.attr = color::with_back(s.attr, 0),
            38 | 48 => {
                let fg = p == 38;
                if params.get(i + 1) == Some(&5) && params.get(i + 2).is_some_and(|&n| n <= 255) {
                    let n = params[i + 2] as u8;
                    s.attr = if fg { color::with_fg256(s.attr, n) } else { color::with_bg256(s.attr, n) };
                    i += 2;
                } else if params.get(i + 1) == Some(&2) {
                    let offset = 2;
                    let Some(rgb) = params.get(i + offset..i + offset + 3) else {
                        break;
                    };
                    if rgb.iter().all(|&n| n <= 255) {
                        let value = ((rgb[0] << 16) | (rgb[1] << 8) | rgb[2]) as u32;
                        s.attr = if fg { color::with_fg_rgb(s.attr, value) } else { color::with_bg_rgb(s.attr, value) };
                    }
                    i += offset + 2;
                }
            }
            _ => {}
        }
        i += 1;
    }
}
