//! Платформенный слой: ввод с клавиатуры/мыши и вывод на экран терминала.
//!
//! Аналог каталога `source/platform` оригинального tvision
//! (`unixcon.cpp`, `win32con.cpp`, `ansiwrit.cpp`, `termio.cpp` ...).
//!
//! Программа работает с терминалом только через трейт [`Backend`]:
//! * `unix::UnixBackend` — Linux/macOS/BSD: termios + ANSI-последовательности;
//! * `windows::WindowsBackend` — консоль Windows 10+: Console API для ввода,
//!   VT-последовательности для вывода;
//! * [`HeadlessBackend`] — «невидимый» терминал для тестов: события задаются
//!   скриптом, а результат отрисовки можно прочитать как текст;
//! * [`ScriptBackend`] — программа по сценарию из переменной окружения
//!   `TVISION_SCRIPT`, со снимками экрана в SVG (для документации).

use std::collections::VecDeque;
use std::time::Duration;

use crate::drawbuf::ScreenBuffer;
use crate::event::{KeyEvent, Mods};
use crate::geometry::Point;

pub mod ansi;
pub mod clipboard;
pub mod script;
pub mod time;
#[cfg(unix)]
pub mod unix;
mod wake;
#[cfg(windows)]
pub mod windows;

/// «Сырое» событие от терминала, ещё не превращённое в [`crate::Event`].
#[derive(Clone, Debug, PartialEq)]
pub enum RawEvent {
    /// Нажата клавиша.
    Key(KeyEvent),
    /// Текст вставки, если бэкенд умеет различать её границы.
    Paste(String),
    /// Состояние мыши: позиция и **текущие** нажатые кнопки.
    /// Программа сама определяет, было ли это нажатие, отпускание или движение,
    /// сравнивая с предыдущим состоянием (так же делает `THardwareInfo` в оригинале).
    Mouse { pos: Point, buttons: u8, mods: Mods, wheel: i8 },
    /// Размер терминала изменился.
    Resize(Point),
    /// Команда от самого «экрана», а не от клавиатуры: например,
    /// графическое окно (tvision-gui) присылает `cm::QUIT`, когда
    /// пользователь закрывает окно крестиком. Превращается в обычное
    /// событие `Event::Command`.
    Command(u16),
}

/// Потокобезопасное пробуждение блокирующего `Backend::read`.
pub type BackendWaker = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Интерфейс терминала.
pub trait Backend {
    /// Текущий размер экрана в ячейках.
    fn size(&self) -> Point;

    /// Ждёт событие не дольше `timeout`. `None` — событий не было.
    fn read(&mut self, timeout: Duration) -> Option<RawEvent>;

    /// Пробудить чтение из другого потока. `read` возвращает `None`, после
    /// чего Program проверяет очередь EventProxy. У сторонних backend без
    /// этого метода доставка происходит после обычного тайм-аута чтения.
    fn waker(&self) -> Option<BackendWaker> {
        None
    }

    /// Выводит экранный буфер. `cursor` — позиция видимого курсора
    /// (`None` — курсор скрыт), `insert` — режим вставки (блочный курсор).
    fn flush(&mut self, screen: &ScreenBuffer, cursor: Option<Point>, insert: bool);

    /// Временно вернуть терминал в обычный режим (для запуска оболочки).
    fn suspend(&mut self) {}

    /// Снова перейти в полноэкранный режим после `suspend`.
    fn resume(&mut self) {}

    /// Подключать ли системный буфер обмена (у настоящих терминалов — да).
    fn system_clipboard(&self) -> bool {
        false
    }

    /// Для тестового терминала — последний выведенный кадр.
    fn last_frame(&self) -> Option<&ScreenBuffer> {
        None
    }
}

/// Действие, возвращающее терминал в обычный режим.
pub(crate) type RestoreFn = Box<dyn Fn() + Send>;

/// Восстановление терминала при панике: поток, в котором создан терминал,
/// и само действие. Глобальное, потому что глобален и хук паники.
static RESTORE: std::sync::Mutex<Option<(std::thread::ThreadId, RestoreFn)>> = std::sync::Mutex::new(None);
static PANIC_HOOK: std::sync::Once = std::sync::Once::new();

#[cfg(any(unix, windows))]
static TERMINAL_OWNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Удерживает терминал до завершения восстановления в Drop бэкенда.
#[cfg(any(unix, windows))]
struct TerminalOwnership;

#[cfg(any(unix, windows))]
impl TerminalOwnership {
    fn acquire() -> std::io::Result<Self> {
        use std::sync::atomic::Ordering;
        TERMINAL_OWNED
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::AlreadyExists, "полноэкранный терминал уже занят"))?;
        Ok(Self)
    }
}

#[cfg(any(unix, windows))]
impl Drop for TerminalOwnership {
    fn drop(&mut self) {
        TERMINAL_OWNED.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Запомнить, как восстановить терминал, и (один раз) поставить хук паники.
///
/// Без хука сообщение о панике печаталось бы ещё в альтернативный экран
/// в «сыром» режиме и пропадало, как только `Drop` терминала возвращал
/// обычный экран. Хук сначала восстанавливает терминал, а потом вызывает
/// прежний хук — и сообщение остаётся на экране. Паника в других потоках
/// (например, в фоновой файловой операции) терминал не трогает.
pub(crate) fn set_terminal_restore(f: RestoreFn) {
    *RESTORE.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::thread::current().id(), f));
    PANIC_HOOK.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let mine = RESTORE.lock().map(|r| matches!(&*r, Some((t, _)) if *t == std::thread::current().id())).unwrap_or(false);
            if mine {
                restore_terminal();
            }
            prev(info);
        }));
    });
}

/// Забыть действие восстановления (терминал закрыт штатно).
pub(crate) fn clear_terminal_restore() {
    RESTORE.lock().unwrap_or_else(|e| e.into_inner()).take();
}

/// Вернуть терминал в обычный режим, если он сейчас в полноэкранном.
///
/// Вызывается из хука паники сам. Нужен, если программа ставит свой хук
/// паники (`std::panic::set_hook`) после создания терминала: тогда
/// вызовите эту функцию в начале своего хука.
pub fn restore_terminal() {
    let f = RESTORE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((_, f)) = f {
        f();
    }
}

pub use script::ScriptBackend;

/// Создаёт терминал, подходящий для текущей ОС. Если задана переменная
/// окружения `TVISION_SCRIPT` — терминал по сценарию ([`ScriptBackend`]).
pub fn default_backend() -> std::io::Result<Box<dyn Backend>> {
    if let Some(script) = ScriptBackend::from_env() {
        return script.map(|b| Box::new(b) as Box<dyn Backend>).map_err(std::io::Error::other);
    }
    #[cfg(unix)]
    {
        Ok(Box::new(unix::UnixBackend::new()?))
    }
    #[cfg(windows)]
    {
        Ok(Box::new(windows::WindowsBackend::new()?))
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "платформа не поддерживается"))
    }
}

/// Тестовый терминал без реального экрана.
///
/// События берутся из очереди `input`; когда очередь пуста, `read` возвращает
/// `None` (программа считает, что пользователь бездействует). Последний
/// выведенный кадр хранится в `frame`.
pub struct HeadlessBackend {
    pub size: Point,
    pub input: VecDeque<RawEvent>,
    pub frame: Option<ScreenBuffer>,
    pub cursor: Option<Point>,
    /// Сколько раз был вызван `flush` (для проверок в тестах).
    pub flushes: usize,
    /// Защита тестов от зависания: когда ввод кончился, после нескольких
    /// пустых чтений терминал начинает «нажимать» Esc (не больше
    /// `esc_budget` раз), чтобы закрыть забытые модальные окна.
    pub esc_budget: usize,
    empty_reads: usize,
}

impl HeadlessBackend {
    pub fn new(width: i32, height: i32) -> Self {
        HeadlessBackend {
            size: Point::new(width, height),
            input: VecDeque::new(),
            frame: None,
            cursor: None,
            flushes: 0,
            esc_budget: 50,
            empty_reads: 0,
        }
    }

    /// Добавляет нажатие клавиши в очередь ввода.
    pub fn push_key(&mut self, k: KeyEvent) {
        self.input.push_back(RawEvent::Key(k));
    }

    /// Добавляет щелчок мышью (нажатие + отпускание) в очередь ввода.
    pub fn push_click(&mut self, x: i32, y: i32) {
        let pos = Point::new(x, y);
        self.input.push_back(RawEvent::Mouse { pos, buttons: 1, mods: Mods::NONE, wheel: 0 });
        self.input.push_back(RawEvent::Mouse { pos, buttons: 0, mods: Mods::NONE, wheel: 0 });
    }
}

impl Backend for HeadlessBackend {
    fn size(&self) -> Point {
        self.size
    }

    fn read(&mut self, _timeout: Duration) -> Option<RawEvent> {
        if let Some(e) = self.input.pop_front() {
            self.empty_reads = 0;
            return Some(e);
        }
        self.empty_reads += 1;
        if self.empty_reads > 5 && self.esc_budget > 0 {
            self.esc_budget -= 1;
            self.empty_reads = 0;
            return Some(RawEvent::Key(KeyEvent::new(crate::event::Key::Esc, Mods::NONE)));
        }
        None
    }

    fn flush(&mut self, screen: &ScreenBuffer, cursor: Option<Point>, _insert: bool) {
        self.frame = Some(screen.clone());
        self.cursor = cursor;
        self.flushes += 1;
    }

    fn last_frame(&self) -> Option<&ScreenBuffer> {
        self.frame.as_ref()
    }
}

#[cfg(all(test, any(unix, windows)))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn terminal_ownership_and_panic_restore_follow_backend_lifetime() {
        fn failed_init() -> std::io::Result<TerminalOwnership> {
            let _ownership = TerminalOwnership::acquire()?;
            Err(std::io::Error::other("ожидаемая ошибка инициализации"))
        }

        assert_eq!(failed_init().err().unwrap().kind(), std::io::ErrorKind::Other);
        let ownership = TerminalOwnership::acquire().unwrap();
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        set_terminal_restore(Box::new(move || {
            n2.fetch_add(1, Ordering::SeqCst);
        }));
        // Второй настоящий бэкенд должен отказать даже без рабочей консоли.
        let error = std::thread::spawn(|| {
            #[cfg(unix)]
            let error = unix::UnixBackend::new().err().unwrap();
            #[cfg(windows)]
            let error = windows::WindowsBackend::new().err().unwrap();
            error.kind()
        })
        .join()
        .unwrap();
        assert_eq!(error, std::io::ErrorKind::AlreadyExists);
        // Паника в другом потоке (фоновая работа) терминал не трогает.
        let _ = std::thread::spawn(|| panic!("паника в фоне (ожидаемая)")).join();
        assert_eq!(n.load(Ordering::SeqCst), 0);
        // Паника в потоке терминала — восстанавливаем, и только один раз.
        let _ = std::panic::catch_unwind(|| panic!("паника в потоке терминала (ожидаемая)"));
        assert_eq!(n.load(Ordering::SeqCst), 1);
        let _ = std::panic::catch_unwind(|| panic!("повторная паника (ожидаемая)"));
        assert_eq!(n.load(Ordering::SeqCst), 1);
        assert_eq!(TerminalOwnership::acquire().err().unwrap().kind(), std::io::ErrorKind::AlreadyExists);
        drop(ownership);
        assert!(TerminalOwnership::acquire().is_ok());
    }
}
