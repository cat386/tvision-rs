//! Сессия дочернего процесса: PTY Linux или ConPTY Windows.
//! Ввод и вывод обслуживаются отдельными потоками и ограниченными очередями.

use crate::vt::valid_size;
use crate::{Event, EventProxy, Info, Message, Point, ViewId};
use std::{
    ffi::OsStr,
    io::{self, Read, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
use linux::Native;
#[cfg(windows)]
use windows::Native;
#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported;
#[cfg(not(any(target_os = "linux", windows)))]
use unsupported::Native;

mod workers;

pub const MAX_INPUT_BYTES: usize = 1024 * 1024;
type Notify = Arc<Mutex<Option<(EventProxy, ViewId)>>>;

/// Событие сессии. Closed означает конец потока вывода, не обязательно exit.
#[derive(Debug)]
pub enum PtyEvent {
    Output(Vec<u8>),
    Error(String),
    Exit(i32),
    Closed,
}

fn notify(target: &Notify, stop: Option<&AtomicBool>) {
    let receiver = target.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if let Some((proxy, id)) = receiver {
        loop {
            match proxy.send(Event::Broadcast(Message::with(crate::cm::TERMINAL_OUTPUT, Info::Id(id)))) {
                Err(TrySendError::Full(_)) if stop.is_some_and(|s| !s.load(Ordering::Acquire)) => thread::sleep(Duration::from_millis(2)),
                _ => break,
            }
        }
    }
}

fn post(tx: &SyncSender<PtyEvent>, mut event: PtyEvent, stop: &AtomicBool, target: &Notify) {
    while !stop.load(Ordering::Acquire) {
        match tx.try_send(event) {
            Ok(()) => {
                notify(target, Some(stop));
                return;
            }
            Err(TrySendError::Full(e)) => {
                event = e;
                thread::sleep(Duration::from_millis(2));
            }
            Err(TrySendError::Disconnected(_)) => return,
        }
    }
}

/// Владеет дочерним процессом, каналами и потоками. Drop закрывает сессию
/// и дожидается потоков; UI никогда не выполняет блокирующую запись в pipe.
pub struct PtySession {
    native: Arc<Mutex<Native>>,
    input: Option<SyncSender<Vec<u8>>>,
    output: Receiver<PtyEvent>,
    stop: Arc<AtomicBool>,
    notify: Notify,
    reader: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
    monitor: Option<JoinHandle<()>>,
    size: Point,
}

impl PtySession {
    /// Программа и аргументы передаются отдельно; оболочка автоматически
    /// не подставляется. Размер — в клетках, проверяется до запуска процесса.
    pub fn spawn(program: impl AsRef<OsStr>, args: &[&str], size: Point) -> io::Result<Self> {
        valid_size(size)?;
        let (native, read, write) = Native::spawn(program.as_ref(), args, size)?;
        let (out_tx, output) = mpsc::sync_channel(64);
        let (input, in_rx) = mpsc::sync_channel::<Vec<u8>>(16);
        let stop = Arc::new(AtomicBool::new(false));
        let notify: Notify = Arc::new(Mutex::new(None));
        let mut session =
            Self { native: Arc::new(Mutex::new(native)), input: Some(input), output, stop, notify, reader: None, writer: None, monitor: None, size };
        let monitor_tx = out_tx.clone();
        let (reader_stop, reader_notify, tx) = (session.stop.clone(), session.notify.clone(), out_tx.clone());
        session.reader = Some(thread::Builder::new().name("tvision-pty-read".into()).spawn(move || {
            workers::read_output(read, tx, reader_stop, reader_notify);
        })?);
        let (writer_stop, writer_notify) = (session.stop.clone(), session.notify.clone());
        session.writer = Some(thread::Builder::new().name("tvision-pty-write".into()).spawn(move || {
            workers::write_input(write, in_rx, out_tx, writer_stop, writer_notify);
        })?);
        let (monitor_native, monitor_stop, monitor_notify) = (session.native.clone(), session.stop.clone(), session.notify.clone());
        session.monitor = Some(thread::Builder::new().name("tvision-pty-exit".into()).spawn(move || {
            workers::monitor_exit(monitor_native, monitor_tx, monitor_stop, monitor_notify);
        })?);
        Ok(session)
    }

    /// Пробуждать UI адресным Broadcast после поступления данных.
    pub fn set_event_proxy(&mut self, proxy: EventProxy, view: ViewId) {
        *self.notify.lock().unwrap_or_else(|p| p.into_inner()) = Some((proxy, view));
        notify(&self.notify, None);
    }

    /// Поставить ввод целиком в очередь. При WouldBlock ничего не принято;
    /// пакет больше MAX_INPUT_BYTES отвергается, а не обрезается.
    pub fn write_input(&self, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > MAX_INPUT_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "слишком большой пакет ввода"));
        }
        self.input.as_ref().ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "сессия закрыта"))?.try_send(bytes.to_vec()).map_err(
            |e| match e {
                TrySendError::Full(_) => io::Error::new(io::ErrorKind::WouldBlock, "очередь ввода заполнена"),
                TrySendError::Disconnected(_) => io::Error::new(io::ErrorKind::BrokenPipe, "ввод закрыт"),
            },
        )
    }
    pub fn try_recv(&self) -> Result<PtyEvent, TryRecvError> {
        self.output.try_recv()
    }
    pub fn size(&self) -> Point {
        self.size
    }
    pub fn resize(&mut self, size: Point) -> io::Result<()> {
        valid_size(size)?;
        self.native.lock().unwrap_or_else(|p| p.into_inner()).resize(size)?;
        self.size = size;
        Ok(())
    }
    pub fn try_wait(&mut self) -> io::Result<Option<i32>> {
        self.native.lock().unwrap_or_else(|p| p.into_inner()).try_wait()
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.input.take();
        self.native.lock().unwrap_or_else(|p| p.into_inner()).terminate();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
        if let Some(monitor) = self.monitor.take() {
            let _ = monitor.join();
        }
    }
}
