//! Сигнал пробуждения: socket pair Unix или auto-reset event Windows.

#[cfg(unix)]
mod native {
    use std::io::{self, Read, Write};
    use std::os::fd::{AsRawFd, RawFd};
    use std::os::unix::net::UnixStream;

    pub(crate) struct WakeSignal {
        reader: UnixStream,
        writer: UnixStream,
    }

    impl WakeSignal {
        pub(crate) fn new() -> io::Result<Self> {
            let (reader, writer) = UnixStream::pair()?;
            reader.set_nonblocking(true)?;
            writer.set_nonblocking(true)?;
            Ok(Self { reader, writer })
        }

        pub(crate) fn wake(&self) {
            loop {
                match (&self.writer).write(&[1]) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    // WouldBlock означает, что в сокете уже есть сигнал.
                    _ => return,
                }
            }
        }

        pub(crate) fn drain(&self) {
            let mut bytes = [0; 256];
            loop {
                match (&self.reader).read(&mut bytes) {
                    Ok(0) => return,
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => return,
                }
            }
        }

        pub(crate) fn fd(&self) -> RawFd {
            self.reader.as_raw_fd()
        }
    }
}

#[cfg(windows)]
mod native {
    use std::io;
    use std::os::raw::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(attributes: *const c_void, manual_reset: i32, initial: i32, name: *const u16) -> *mut c_void;
        fn SetEvent(event: *mut c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub(crate) struct WakeSignal(*mut c_void);
    // SAFETY: kernel event предназначен для межпоточной синхронизации;
    // дескриптор закрывается только после удаления последнего Arc владельца.
    unsafe impl Send for WakeSignal {}
    // SAFETY: SetEvent/ожидание одного kernel event безопасны из разных потоков.
    unsafe impl Sync for WakeSignal {}

    impl WakeSignal {
        pub(crate) fn new() -> io::Result<Self> {
            // SAFETY: необязательные параметры равны null; auto-reset event.
            let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
            if event.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(Self(event))
            }
        }

        pub(crate) fn wake(&self) {
            // SAFETY: self владеет живым kernel event.
            unsafe {
                SetEvent(self.0);
            }
        }

        pub(crate) fn handle(&self) -> *mut c_void {
            self.0
        }
    }

    impl Drop for WakeSignal {
        fn drop(&mut self) {
            // SAFETY: единственное закрытие принадлежащего self дескриптора.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(any(unix, windows))]
pub(crate) use native::WakeSignal;

#[cfg(all(test, any(unix, windows)))]
mod tests {
    use super::WakeSignal;
    use std::sync::{Arc, Barrier};

    #[test]
    fn native_signal_interrupts_os_wait() {
        let signal = Arc::new(WakeSignal::new().unwrap());
        let barrier = Arc::new(Barrier::new(2));
        let worker_signal = signal.clone();
        let worker_barrier = barrier.clone();
        let worker = std::thread::spawn(move || {
            worker_barrier.wait();
            worker_signal.wake();
        });
        barrier.wait();
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn WaitForMultipleObjects(n: u32, handles: *const *mut std::os::raw::c_void, all: i32, ms: u32) -> u32;
            }
            let handles = [signal.handle()];
            // SAFETY: живой дескриптор signal, массив из одного элемента.
            assert_eq!(unsafe { WaitForMultipleObjects(1, handles.as_ptr(), 0, 3000) }, 0);
        }
        #[cfg(unix)]
        {
            #[repr(C)]
            struct PollFd {
                fd: i32,
                events: i16,
                revents: i16,
            }
            #[cfg(any(target_os = "linux", target_os = "android"))]
            type Nfds = std::os::raw::c_ulong;
            #[cfg(not(any(target_os = "linux", target_os = "android")))]
            type Nfds = std::os::raw::c_uint;
            extern "C" {
                fn poll(fds: *mut PollFd, count: Nfds, ms: i32) -> i32;
            }
            let mut fd = PollFd { fd: signal.fd(), events: 1, revents: 0 };
            // SAFETY: живой дескриптор signal, одна структура pollfd на стеке.
            assert_eq!(unsafe { poll(&mut fd, 1, 3000) }, 1);
            assert_eq!(fd.revents & 1, 1);
            signal.drain();
            fd.revents = 0;
            // SAFETY: тот же живой дескриптор, неблокирующая проверка.
            assert_eq!(unsafe { poll(&mut fd, 1, 0) }, 0);
        }
        worker.join().unwrap();
    }
}
