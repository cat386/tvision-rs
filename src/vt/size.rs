//! Общий предел размеров терминального экрана и его PTY-сессии.

use crate::Point;
use std::io;

pub(crate) fn valid_size(size: Point) -> io::Result<Point> {
    if size.x < 1 || size.y < 1 || size.x > 1000 || size.y > 1000 || size.x as i64 * size.y as i64 > 100_000 {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "размер терминала: 1..1000, не более 100000 ячеек"))
    } else {
        Ok(size)
    }
}
