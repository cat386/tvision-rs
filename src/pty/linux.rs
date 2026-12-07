//! PTY Unix98; setsid и controlling terminal выполняются только в дочернем процессе.

use crate::Point;
use std::{
    ffi::{c_char, CStr, OsStr},
    fs::{File, OpenOptions},
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::OpenOptionsExt,
            process::{CommandExt, ExitStatusExt},
        },
    },
    process::{Child, Command, Stdio},
};

extern "C" {
    fn posix_openpt(flags: i32) -> i32;
    fn grantpt(fd: i32) -> i32;
    fn unlockpt(fd: i32) -> i32;
    fn ptsname_r(fd: i32, name: *mut c_char, len: usize) -> i32;
    fn setsid() -> i32;
    fn ioctl(fd: i32, request: std::os::raw::c_ulong, ...) -> i32;
    fn kill(pid: i32, signal: i32) -> i32;
}
#[repr(C)]
struct Winsize {
    rows: u16,
    cols: u16,
    xpixel: u16,
    ypixel: u16,
}

pub(super) struct Native {
    child: Child,
    master: File,
}
impl Native {
    pub(super) fn spawn(program: &OsStr, args: &[&str], size: Point) -> io::Result<(Self, File, File)> {
        // SAFETY: Linux O_RDWR|O_NOCTTY|O_NONBLOCK|O_CLOEXEC, без указателей.
        let fd = unsafe { posix_openpt(2 | 0x100 | 0x800 | 0x80000) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd только что создан, File получает единственное владение.
        let master = unsafe { File::from_raw_fd(fd) };
        // SAFETY: master — живой master PTY.
        if unsafe { grantpt(fd) } != 0 || unsafe { unlockpt(fd) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut name: [c_char; 256] = [0; 256];
        // SAFETY: буфер writable, размер соответствует массиву.
        let result = unsafe { ptsname_r(fd, name.as_mut_ptr(), name.len()) };
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result));
        }
        // SAFETY: успешный ptsname_r записал завершающий NUL.
        let path = OsStr::from_bytes(unsafe { CStr::from_ptr(name.as_ptr()) }.to_bytes());
        let slave = OpenOptions::new().read(true).write(true).custom_flags(0x100).open(path)?;
        resize(&master, size)?;
        let mut command = Command::new(program);
        command
            .args(args)
            .env("TERM", "xterm-256color")
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        // SAFETY: pre_exec использует только async-signal-safe setsid/ioctl;
        // Дескриптор 0 к этому моменту уже переназначен на slave PTY.
        unsafe {
            command.pre_exec(move || {
                if setsid() < 0 || ioctl(0, 0x540E, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let read = master.try_clone()?;
        let write = master.try_clone()?;
        let child = command.spawn()?;
        Ok((Self { child, master }, read, write))
    }
    pub(super) fn resize(&mut self, size: Point) -> io::Result<()> {
        resize(&self.master, size)
    }
    pub(super) fn close_exited(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
        None
    }
    pub(super) fn try_wait(&mut self) -> io::Result<Option<i32>> {
        Ok(self.child.try_wait()?.map(|s| s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))))
    }
    pub(super) fn terminate(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            // SAFETY: процесс ещё не reaped; его pid не переиспользован.
            // Отрицательный pid адресует созданную нами группу setsid.
            unsafe {
                kill(-(self.child.id() as i32), 9);
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
impl Drop for Native {
    fn drop(&mut self) {
        self.terminate();
    }
}
fn resize(master: &File, size: Point) -> io::Result<()> {
    let size = Winsize { rows: size.y as u16, cols: size.x as u16, xpixel: 0, ypixel: 0 };
    // SAFETY: корректные TIOCSWINSZ и Winsize для Linux, живой master fd.
    if unsafe { ioctl(master.as_raw_fd(), 0x5414, &size) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
