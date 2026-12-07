use crate::Point;
use std::{ffi::OsStr, fs::File, io};
pub(super) struct Native;
impl Native {
    pub(super) fn spawn(_: &OsStr, _: &[&str], _: Point) -> io::Result<(Self, File, File)> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "PTY поддержан только в Linux и Windows"))
    }
    pub(super) fn resize(&mut self, _: Point) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub(super) fn try_wait(&mut self) -> io::Result<Option<i32>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub(super) fn terminate(&mut self) {}
    pub(super) fn close_exited(&mut self) -> Option<Box<dyn FnOnce() + Send>> {
        None
    }
}
