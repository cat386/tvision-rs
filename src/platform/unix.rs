//! Терминал Unix (Linux, macOS, BSD): termios + ANSI-последовательности.
//!
//! Аналог `platform/unixcon.cpp`, `termio.cpp`, `sigwinch.cpp` оригинала.
//! Чтобы не зависеть от крейта `libc`, нужные функции объявлены вручную.
//! Структура `termios` различается между ОС, поэтому мы не обращаемся к её
//! полям, а используем `cfmakeraw()` — она сама включает «сырой» режим.

use std::io::{self, Write};
use std::os::raw::{c_int, c_ulong, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::ansi::{AnsiWriter, InputParser, Parsed, ENTER_SEQ, LEAVE_SEQ};
use super::{Backend, RawEvent};
use crate::drawbuf::ScreenBuffer;
use crate::event::{Key, KeyEvent, Mods};
use crate::geometry::Point;

/// Непрозрачный буфер под `struct termios` (с запасом по размеру).
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct Termios([u8; 256]);

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

#[repr(C)]
#[derive(Default)]
struct Winsize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
type NfdsT = c_ulong;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
type NfdsT = std::os::raw::c_uint;

#[cfg(any(target_os = "linux", target_os = "android"))]
const TIOCGWINSZ: c_ulong = 0x5413;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const TIOCGWINSZ: c_ulong = 0x40087468;

const POLLIN: i16 = 1;
const TCSANOW: c_int = 0;
const STDIN: c_int = 0;
const STDOUT: c_int = 1;
const PASTE_ON: &[u8] = b"\x1b[?2004h";
const PASTE_OFF: &[u8] = b"\x1b[?2004l";

extern "C" {
    fn tcgetattr(fd: c_int, t: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, act: c_int, t: *const Termios) -> c_int;
    fn cfmakeraw(t: *mut Termios);
    fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, n: usize) -> isize;
    fn poll(fds: *mut PollFd, nfds: NfdsT, timeout: c_int) -> c_int;
    fn isatty(fd: c_int) -> c_int;
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    fn signal(sig: c_int, handler: usize) -> usize;
    fn raise(sig: c_int) -> c_int;
}

// ----------------------------------------------------------------------
// Сигналы завершения: SIGHUP (закрыли окно терминала) и SIGTERM (kill).
// ----------------------------------------------------------------------
//
// По умолчанию они убивают процесс сразу, и терминал остаётся в «сыром»
// режиме и альтернативном экране. Обработчик возвращает терминал в обычный
// режим и повторяет сигнал с прежним обработчиком. В обработчике можно
// вызывать только async-signal-safe функции (`write`, `tcsetattr`,
// `signal`, `raise`), поэтому исходные настройки лежат в статическом
// буфере, а не за мьютексом.

const SIGHUP: c_int = 1;
const SIGTERM: c_int = 15;
const SIG_DFL: usize = 0;
const SIG_IGN: usize = 1;
const SIG_ERR: usize = usize::MAX;

struct SignalSaved(std::cell::UnsafeCell<Termios>);
// SAFETY: буфер пишется только в `UnixBackend::new` до взвода
// `SIGNAL_ARMED`, а читается обработчиком сигнала только после него.
unsafe impl Sync for SignalSaved {}
static SIGNAL_SAVED: SignalSaved = SignalSaved(std::cell::UnsafeCell::new(Termios([0; 256])));
static SIGNAL_ARMED: AtomicBool = AtomicBool::new(false);
static PREV_HUP: AtomicUsize = AtomicUsize::new(SIG_DFL);
static PREV_TERM: AtomicUsize = AtomicUsize::new(SIG_DFL);

extern "C" fn on_terminate_signal(sig: c_int) {
    if SIGNAL_ARMED.swap(false, Ordering::SeqCst) {
        // SAFETY: только async-signal-safe вызовы; буфер заполнен до взвода.
        unsafe {
            write(STDOUT, PASTE_OFF.as_ptr() as *const c_void, PASTE_OFF.len());
            write(STDOUT, LEAVE_SEQ.as_ptr() as *const c_void, LEAVE_SEQ.len());
            tcsetattr(STDIN, TCSANOW, SIGNAL_SAVED.0.get());
        }
    }
    let prev = if sig == SIGHUP { PREV_HUP.load(Ordering::SeqCst) } else { PREV_TERM.load(Ordering::SeqCst) };
    // SAFETY: возвращаем прежний обработчик и повторяем сигнал — процесс
    // завершится так же, как завершился бы без нас.
    unsafe {
        signal(sig, prev);
        raise(sig);
    }
}

/// Ставит обработчики SIGHUP/SIGTERM (кроме тех, что программа игнорирует).
fn arm_signals(saved: Termios) {
    // SAFETY: обработчик ещё не взведён и буфер не читает.
    unsafe { *SIGNAL_SAVED.0.get() = saved };
    SIGNAL_ARMED.store(true, Ordering::SeqCst);
    for (sig, prev) in [(SIGHUP, &PREV_HUP), (SIGTERM, &PREV_TERM)] {
        // SAFETY: `on_terminate_signal` — extern "C" fn(c_int), как и требует `signal`.
        let old = unsafe { signal(sig, on_terminate_signal as extern "C" fn(c_int) as usize) };
        if old == SIG_IGN || old == SIG_ERR {
            // Сигнал игнорировался (например, `nohup`) — так и оставляем.
            // SAFETY: SIG_IGN — допустимое значение обработчика для `signal`.
            unsafe { signal(sig, SIG_IGN) };
            prev.store(SIG_IGN, Ordering::SeqCst);
        } else {
            prev.store(old, Ordering::SeqCst);
        }
    }
}

/// Снимает обработчики: терминал уже восстановлен штатно.
fn disarm_signals() {
    SIGNAL_ARMED.store(false, Ordering::SeqCst);
    for (sig, prev) in [(SIGHUP, &PREV_HUP), (SIGTERM, &PREV_TERM)] {
        // SAFETY: возвращаем обработчик, который был до `arm_signals`.
        unsafe { signal(sig, prev.load(Ordering::SeqCst)) };
    }
}

/// Восстановление при панике (см. [`super::set_terminal_restore`]).
fn restore_on_panic(saved: Termios) -> super::RestoreFn {
    Box::new(move || {
        let mut out = io::stdout();
        let _ = out.write_all(PASTE_OFF);
        let _ = out.write_all(LEAVE_SEQ.as_bytes());
        let _ = out.flush();
        // SAFETY: `saved` — настройки, прочитанные `tcgetattr` при запуске.
        unsafe {
            tcsetattr(STDIN, TCSANOW, &saved);
        }
    })
}

/// Терминал Unix.
pub struct UnixBackend {
    /// Исходные настройки терминала — восстанавливаются при выходе.
    saved: Termios,
    size: Point,
    writer: AnsiWriter,
    parser: InputParser,
    /// Прочитанные, но ещё не разобранные байты.
    inbuf: Vec<u8>,
    wake: Arc<super::wake::WakeSignal>,
    woken: bool,
    incomplete_since: Option<Instant>,
    _ownership: super::TerminalOwnership,
}

impl UnixBackend {
    /// Переводит терминал в полноэкранный «сырой» режим.
    pub fn new() -> io::Result<Self> {
        let ownership = super::TerminalOwnership::acquire()?;
        let wake = Arc::new(super::wake::WakeSignal::new()?);
        // SAFETY: `saved` и `raw` — буферы не меньше `struct termios` с
        // выравниванием 8; функции termios получают на них корректные указатели.
        unsafe {
            if isatty(STDIN) == 0 {
                return Err(io::Error::other("стандартный ввод не является терминалом"));
            }
            let mut saved = Termios([0; 256]);
            if tcgetattr(STDIN, &mut saved) != 0 {
                return Err(io::Error::last_os_error());
            }
            let mut raw = saved;
            cfmakeraw(&mut raw);
            if tcsetattr(STDIN, TCSANOW, &raw) != 0 {
                return Err(io::Error::last_os_error());
            }
            let mut b = UnixBackend {
                saved,
                size: Point::new(80, 25),
                writer: AnsiWriter::new(),
                parser: InputParser::new(),
                inbuf: Vec::new(),
                wake,
                woken: false,
                incomplete_since: None,
                _ownership: ownership,
            };
            b.size = b.query_size();
            super::set_terminal_restore(restore_on_panic(saved));
            arm_signals(saved);
            let mut out = io::stdout();
            out.write_all(ENTER_SEQ.as_bytes())?;
            out.write_all(PASTE_ON)?;
            out.flush()?;
            Ok(b)
        }
    }

    /// Узнаёт размер терминала через ioctl(TIOCGWINSZ).
    fn query_size(&self) -> Point {
        let mut ws = Winsize::default();
        // SAFETY: `ws` повторяет `struct winsize`; ioctl пишет только в неё.
        let r = unsafe { ioctl(STDOUT, TIOCGWINSZ, &mut ws as *mut Winsize) };
        if r == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
            Point::new(ws.ws_col as i32, ws.ws_row as i32)
        } else {
            self.size
        }
    }

    /// Ждёт данных на stdin не дольше `ms` миллисекунд и дочитывает их в буфер.
    fn fill(&mut self, ms: i32) -> bool {
        let mut fds = [PollFd { fd: STDIN, events: POLLIN, revents: 0 }, PollFd { fd: self.wake.fd(), events: POLLIN, revents: 0 }];
        // SAFETY: два живых дескриптора и массив из двух pollfd на стеке.
        let r = unsafe { poll(fds.as_mut_ptr(), fds.len() as NfdsT, ms) };
        if r > 0 && fds[1].revents & POLLIN != 0 {
            self.wake.drain();
            self.woken = true;
        }
        if r <= 0 || fds[0].revents & POLLIN == 0 {
            return false;
        }
        let mut tmp = [0u8; 1024];
        // SAFETY: `read` пишет не больше `tmp.len()` байт в `tmp`.
        let n = unsafe { read(STDIN, tmp.as_mut_ptr() as *mut c_void, tmp.len()) };
        if n > 0 {
            self.inbuf.extend_from_slice(&tmp[..n as usize]);
            true
        } else {
            false
        }
    }

    /// Пытается разобрать событие из уже прочитанных байтов.
    fn take_event(&mut self) -> Option<RawEvent> {
        loop {
            if self.inbuf.is_empty() {
                self.incomplete_since = None;
                return None;
            }
            match self.parser.parse(&self.inbuf) {
                Parsed::Event(e, n) => {
                    self.incomplete_since = None;
                    self.inbuf.drain(..n);
                    return Some(e);
                }
                Parsed::Skip(n) => {
                    self.incomplete_since = None;
                    self.inbuf.drain(..n.max(1));
                }
                Parsed::Incomplete => {
                    // Дедлайн сохраняется между пробуждениями EventProxy:
                    // непрерывные сообщения не должны откладывать Esc навсегда.
                    let since = *self.incomplete_since.get_or_insert_with(Instant::now);
                    let left = Duration::from_millis(30).saturating_sub(since.elapsed());
                    if self.woken && !left.is_zero() {
                        return None;
                    }
                    if !left.is_zero() && self.fill(left.as_millis().max(1) as i32) {
                        continue;
                    }
                    if self.woken && since.elapsed() < Duration::from_millis(30) {
                        return None;
                    }
                    if self.parser.in_paste() {
                        return None;
                    }
                    // Не дослал: одиночный ESC — это клавиша Esc.
                    if self.inbuf[0] == 0x1b {
                        self.inbuf.drain(..1);
                        self.incomplete_since = None;
                        return Some(RawEvent::Key(KeyEvent::new(Key::Esc, Mods::NONE)));
                    }
                    // Обрывок UTF-8 — выбрасываем.
                    self.inbuf.drain(..1);
                    self.incomplete_since = None;
                }
            }
        }
    }
}

impl Backend for UnixBackend {
    fn waker(&self) -> Option<super::BackendWaker> {
        let wake = Arc::downgrade(&self.wake);
        Some(Arc::new(move || {
            if let Some(wake) = wake.upgrade() {
                wake.wake();
            }
        }))
    }
    fn size(&self) -> Point {
        self.size
    }

    fn read(&mut self, timeout: Duration) -> Option<RawEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            // Изменение размера окна проверяем опросом вместо обработчика SIGWINCH:
            // это проще и не требует глобального состояния.
            let s = self.query_size();
            if s != self.size {
                self.size = s;
                self.writer.invalidate();
                return Some(RawEvent::Resize(s));
            }
            if let Some(e) = self.take_event() {
                return Some(e);
            }
            if self.woken {
                self.woken = false;
                return None;
            }
            let now = Instant::now();
            if now >= deadline {
                self.fill(0);
                let event = self.take_event();
                self.woken = false;
                return event;
            }
            // Ждём порциями не больше 100 мс, чтобы вовремя заметить изменение размера.
            let left = (deadline - now).as_millis().min(100) as i32;
            self.fill(left.max(1));
        }
    }

    fn suspend(&mut self) {
        let mut out = io::stdout();
        let _ = out.write_all(PASTE_OFF);
        let _ = out.write_all(LEAVE_SEQ.as_bytes());
        let _ = out.flush();
        // SAFETY: `saved` — настройки, прочитанные `tcgetattr` при запуске.
        unsafe {
            tcsetattr(STDIN, TCSANOW, &self.saved);
        }
    }

    fn resume(&mut self) {
        // SAFETY: `raw` — копия `saved` (буфер под `struct termios`).
        unsafe {
            let mut raw = self.saved;
            cfmakeraw(&mut raw);
            tcsetattr(STDIN, TCSANOW, &raw);
        }
        let mut out = io::stdout();
        let _ = out.write_all(ENTER_SEQ.as_bytes());
        let _ = out.write_all(PASTE_ON);
        let _ = out.flush();
        self.writer.invalidate();
        self.inbuf.clear();
        self.parser = InputParser::new();
        self.size = self.query_size();
    }

    fn system_clipboard(&self) -> bool {
        true
    }

    fn flush(&mut self, screen: &ScreenBuffer, cursor: Option<Point>, insert: bool) {
        let s = self.writer.render(screen, cursor, insert);
        let mut out = io::stdout().lock();
        let _ = out.write_all(s.as_bytes());
        let _ = out.flush();
    }
}

impl Drop for UnixBackend {
    /// Восстанавливаем терминал (при панике — ещё и хук паники, см.
    /// [`super::set_terminal_restore`]).
    fn drop(&mut self) {
        disarm_signals();
        super::clear_terminal_restore();
        let mut out = io::stdout();
        let _ = out.write_all(PASTE_OFF);
        let _ = out.write_all(LEAVE_SEQ.as_bytes());
        let _ = out.flush();
        // SAFETY: `saved` — настройки, прочитанные `tcgetattr` при запуске.
        unsafe {
            tcsetattr(STDIN, TCSANOW, &self.saved);
        }
    }
}
