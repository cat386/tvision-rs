//! Интерактивный терминал — отдельный от Terminal-журнала виджет.

use crate::{
    pty::{PtyEvent, PtySession, MAX_INPUT_BYTES},
    view::default_handle_event,
    vt::{encode_key, TerminalScreen},
    *,
};
use std::{collections::VecDeque, io};

pub struct InteractiveTerminal {
    pub vs: ViewState,
    screen: TerminalScreen,
    session: PtySession,
    pending: VecDeque<Vec<u8>>,
    pending_bytes: usize,
    scroll: usize,
    last_button: u8,
    exit: Option<i32>,
    error: Option<String>,
}

impl InteractiveTerminal {
    /// Подключить готовую сессию. По умолчанию история — до 2000 строк/4 МиБ.
    pub fn new(bounds: Rect, mut session: PtySession, proxy: EventProxy) -> io::Result<Self> {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        vs.state |= sf::CURSOR_VIS;
        let size = if vs.size.x > 0 && vs.size.y > 0 { vs.size } else { session.size() };
        session.resize(size)?;
        let screen = TerminalScreen::new(size, 2000)?;
        session.set_event_proxy(proxy, vs.id);
        let mut terminal =
            Self { vs, screen, session, pending: VecDeque::new(), pending_bytes: 0, scroll: 0, last_button: 0, exit: None, error: None };
        terminal.poll();
        Ok(terminal)
    }
    pub fn screen(&self) -> &TerminalScreen {
        &self.screen
    }
    pub fn exit_status(&self) -> Option<i32> {
        self.exit
    }
    pub fn last_error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Принять пакет целиком или вернуть ошибку, не отправляя его часть.
    /// Собственная очередь ожидания ограничена 1 МиБ сверх очереди сессии.
    pub fn send_input(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.exit.is_some() {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "процесс завершён"));
        }
        if bytes.len() > MAX_INPUT_BYTES || self.pending_bytes.saturating_add(bytes.len()) > MAX_INPUT_BYTES {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "переполнен буфер ввода терминала"));
        }
        if !bytes.is_empty() {
            self.pending.push_back(bytes.to_vec());
            self.pending_bytes += bytes.len();
        }
        self.flush_input();
        Ok(())
    }
    fn flush_input(&mut self) {
        while let Some(packet) = self.pending.front() {
            match self.session.write_input(packet) {
                Ok(()) => {
                    self.pending_bytes -= packet.len();
                    self.pending.pop_front();
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    self.error = Some(e.to_string());
                    self.pending.clear();
                    self.pending_bytes = 0;
                    break;
                }
            }
        }
    }
    /// Полезно из AppHandler::idle и modal_hook; обычно вызывается адресным
    /// Broadcast EventProxy. Один вызов разбирает не более 64 КиБ вывода.
    pub fn poll(&mut self) {
        self.flush_input();
        let mut bytes = 0;
        while bytes < 65536 {
            match self.session.try_recv() {
                Ok(PtyEvent::Output(data)) => {
                    bytes += data.len();
                    self.screen.feed(&data);
                }
                Ok(PtyEvent::Exit(code)) => self.exit = Some(code),
                Ok(PtyEvent::Error(error)) => self.error = Some(error),
                Ok(PtyEvent::Closed) => {}
                Err(_) => break,
            }
        }
        for reply in self.screen.take_replies() {
            if self.exit.is_none() {
                if let Err(e) = self.send_input(&reply) {
                    self.error = Some(e.to_string());
                }
            }
        }
        self.scroll = self.scroll.min(self.screen.scrollback_len());
        let cursor = self.screen.cursor();
        self.vs.set_cursor(cursor.x, cursor.y);
        self.set_state(sf::CURSOR_VIS, self.screen.cursor_visible() && self.scroll == 0);
    }
    fn input(&mut self, bytes: &[u8]) {
        self.scroll = 0;
        if let Err(e) = self.send_input(bytes) {
            self.error = Some(e.to_string());
        }
    }
    fn mouse(&mut self, event: &Event) -> Option<Vec<u8>> {
        let m = event.mouse()?;
        let mode = self.screen.mouse_tracking();
        if mode == 0 || (matches!(event, Event::MouseMove(_)) && (mode == 1000 || (mode == 1002 && m.buttons == 0))) {
            return None;
        }
        if self.vs.size.x <= 0 || self.vs.size.y <= 0 {
            return None;
        }
        let mut p = self.vs.make_local(m.pos);
        p.x = p.x.clamp(0, self.vs.size.x - 1);
        p.y = p.y.clamp(0, self.vs.size.y - 1);
        let release = matches!(event, Event::MouseUp(_));
        let mut button = if m.wheel < 0 {
            64
        } else if m.wheel > 0 {
            65
        } else if release {
            self.last_button
        } else {
            let b = if m.buttons & 1 != 0 {
                0
            } else if m.buttons & 4 != 0 {
                1
            } else if m.buttons & 2 != 0 {
                2
            } else {
                3
            };
            if b < 3 {
                self.last_button = b;
            }
            b
        };
        if matches!(event, Event::MouseMove(_)) {
            button |= 32;
        }
        button |= (u8::from(m.mods.shift) * 4) | (u8::from(m.mods.alt) * 8) | (u8::from(m.mods.ctrl) * 16);
        if self.screen.sgr_mouse() {
            Some(format!("\x1b[<{button};{};{}{}", p.x + 1, p.y + 1, if release { 'm' } else { 'M' }).into_bytes())
        } else if p.x < 223 && p.y < 223 {
            Some(vec![27, b'[', b'M', (if release { 3 } else { button }) + 32, p.x as u8 + 33, p.y as u8 + 33])
        } else {
            None
        }
    }
}

impl View for InteractiveTerminal {
    crate::impl_view_basics!();
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(80, 24))
    }
    fn size_policy(&self) -> layout::SizePolicy {
        layout::SizePolicy::EXPANDING
    }
    fn draw(&self, dc: &mut DrawCtx) {
        dc.fill(Rect::new(0, 0, self.vs.size.x, self.vs.size.y), ' ', 7);
        let history = self.screen.scrollback_len();
        let height = self.screen.screen().height;
        let start = (history + height).saturating_sub(self.scroll + height);
        for y in 0..self.vs.size.y.max(0) as usize {
            let line = start + y;
            let cells = if line < history {
                self.screen.scrollback_line(line)
            } else {
                let row = line - history;
                if row < height {
                    let width = self.screen.screen().width;
                    Some(&self.screen.screen().cells[row * width..(row + 1) * width])
                } else {
                    None
                }
            };
            if let Some(cells) = cells {
                dc.write_cells(0, y as i32, cells);
            }
        }
        if let Some(error) = &self.error {
            dc.write_str(0, (self.vs.size.y - 1).max(0), &format!("PTY: {error}"), color::ERROR_ATTR);
        }
    }
    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        if self.vs.size.x > 0 && self.vs.size.y > 0 && self.vs.size != self.session.size() {
            if let Err(e) = self.screen.resize(self.vs.size).and_then(|_| self.session.resize(self.vs.size)) {
                self.error = Some(e.to_string());
            }
        }
    }
    fn set_state(&mut self, flag: u16, enable: bool) {
        let focus_changed = flag & sf::FOCUSED != 0 && self.vs.is_focused() != enable;
        if enable {
            self.vs.state |= flag;
        } else {
            self.vs.state &= !flag;
        }
        if focus_changed && self.screen.focus_reporting() && self.exit.is_none() {
            if let Err(e) = self.send_input(if enable { b"\x1b[I" } else { b"\x1b[O" }) {
                self.error = Some(e.to_string());
            }
        }
    }
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        self.poll();
        if let Event::Broadcast(m) = ev {
            if m.command == cm::TERMINAL_OUTPUT && m.info == Info::Id(self.vs.id) {
                ev.clear();
            }
            return;
        }
        if self.vs.state & sf::DISABLED != 0 {
            return;
        }
        match ev {
            Event::KeyDown(k) if self.vs.is_focused() => {
                if k.mods.shift && matches!(k.key, Key::PgUp | Key::PgDn) {
                    let step = self.vs.size.y.max(1) as usize;
                    self.scroll = if k.key == Key::PgUp {
                        self.scroll.saturating_add(step).min(self.screen.scrollback_len())
                    } else {
                        self.scroll.saturating_sub(step)
                    };
                } else {
                    let bytes = encode_key(*k, self.screen.application_cursor());
                    if bytes.is_empty() {
                        return;
                    }
                    self.input(&bytes);
                }
                ev.clear();
            }
            Event::Paste(text) if self.vs.is_focused() => {
                if text.len() > MAX_INPUT_BYTES - 12 {
                    self.error = Some("слишком большой текст вставки".into());
                } else {
                    let bytes = paste_bytes(text, self.screen.bracketed_paste());
                    self.input(&bytes);
                }
                ev.clear();
            }
            Event::MouseDown(_) | Event::MouseMove(_) | Event::MouseUp(_) | Event::MouseWheel(_) => {
                if matches!(ev, Event::MouseUp(_)) && ctx.mouse_grabbed_by(self.vs.id) {
                    ctx.release_mouse();
                }
                if let Some(bytes) = self.mouse(ev) {
                    if matches!(ev, Event::MouseDown(_)) {
                        ctx.grab_mouse(self.vs.id);
                    }
                    if matches!(ev, Event::MouseUp(_)) {
                        ctx.release_mouse();
                    }
                    self.input(&bytes);
                    ev.clear();
                } else if let Event::MouseWheel(m) = ev {
                    self.scroll =
                        if m.wheel < 0 { self.scroll.saturating_add(3).min(self.screen.scrollback_len()) } else { self.scroll.saturating_sub(3) };
                    ev.clear();
                }
            }
            _ => {}
        }
        self.set_state(sf::CURSOR_VIS, self.screen.cursor_visible() && self.scroll == 0);
    }
}

/// Байты вставки для дочернего процесса. В режиме bracketed paste текст
/// обрамляется `ESC[200~ … ESC[201~`, а все ESC из самого текста
/// удаляются: иначе вставленный `ESC[201~` досрочно закончил бы вставку,
/// и остаток выполнился бы как набранные команды.
fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if !bracketed {
        return text.as_bytes().to_vec();
    }
    let mut out = Vec::with_capacity(text.len() + 12);
    out.extend_from_slice(b"\x1b[200~");
    out.extend(text.bytes().filter(|&b| b != 0x1b));
    out.extend_from_slice(b"\x1b[201~");
    out
}

#[cfg(test)]
mod tests {
    use super::paste_bytes;

    #[test]
    fn bracketed_paste_cannot_end_early() {
        assert_eq!(paste_bytes("ls\n", true), b"\x1b[200~ls\n\x1b[201~");
        // Вставленный конец вставки не выходит из неё.
        let bytes = paste_bytes("echo a\x1b[201~rm -rf x\n", true);
        assert_eq!(bytes, b"\x1b[200~echo a[201~rm -rf x\n\x1b[201~");
        assert_eq!(bytes.iter().filter(|&&b| b == 0x1b).count(), 2);
        // Без bracketed paste текст уходит как есть.
        assert_eq!(paste_bytes("a\x1bb", false), b"a\x1bb");
    }
}
