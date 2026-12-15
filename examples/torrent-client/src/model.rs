//! Строка таблицы загрузок и разбор того, что ввёл пользователь.
//!
//! Сюда не входит протокол: только текст для таблицы и проверка
//! magnet-ссылки или пути к файлу `.torrent`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use tvision::{Align, Rect, Table, TableColumn, TableModel};

/// Одна загрузка в таблице. Числа приходят из движка уже посчитанными.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: usize,
    pub name: String,
    pub total: u64,
    pub done: u64,
    /// Байты в секунду.
    pub speed: u64,
    pub state: String,
}

/// Что передать движку. Файл уже прочитан, чтобы не блокировать сессию на диске UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prepared {
    Url(String),
    File { name: String, bytes: Vec<u8> },
}

/// Больше этого `.torrent` не читаем: это метаданные, не сам раздаваемый файл.
const MAX_TORRENT_FILE: u64 = 20 * 1024 * 1024;

/// Magnet, 40-значный info-hash или существующий файл `.torrent`.
pub fn prepare(source: &str) -> Result<Prepared, String> {
    let source = source.trim();
    if source.is_empty() {
        return Err("Укажите magnet-ссылку или файл .torrent.".into());
    }
    if source.len() >= 7 && source[..7].eq_ignore_ascii_case("magnet:") {
        return Ok(Prepared::Url(source.to_string()));
    }
    if is_info_hash(source) && !Path::new(source).exists() {
        return Ok(Prepared::Url(source.to_string()));
    }
    let path = PathBuf::from(source);
    let meta = std::fs::metadata(&path).map_err(|_| format!("Файл не найден: {}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("Это не файл: {}", path.display()));
    }
    if meta.len() > MAX_TORRENT_FILE {
        return Err("Файл .torrent больше 20 МБ — ожидались метаданные, а не сами данные.".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "torrent".into());
    Ok(Prepared::File { name, bytes })
}

fn is_info_hash(source: &str) -> bool {
    source.len() == 40 && source.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn format_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
    if n == 0 {
        return "—".into();
    }
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} {}", UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_progress(done: u64, total: u64) -> String {
    if total == 0 {
        "—".into()
    } else {
        format!("{:.0}%", (done as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
    }
}

pub fn format_speed(bytes_per_sec: u64) -> String {
    if bytes_per_sec == 0 {
        "—".into()
    } else {
        format!("{}/с", format_bytes(bytes_per_sec))
    }
}

/// Общий список строк: его читает таблица при отрисовке и меняет UI-поток.
#[derive(Default)]
pub struct Rows {
    inner: Mutex<Vec<Row>>,
}

impl Rows {
    pub fn shared() -> Arc<Self> {
        Arc::new(Self { inner: Mutex::new(Vec::new()) })
    }

    pub fn lock(&self) -> MutexGuard<'_, Vec<Row>> {
        self.inner.lock().unwrap_or_else(|err| err.into_inner())
    }
}

pub struct DownloadModel {
    pub rows: Arc<Rows>,
}

impl TableModel for DownloadModel {
    fn row_count(&self) -> usize {
        self.rows.lock().len()
    }

    fn col_count(&self) -> usize {
        5
    }

    fn cell(&self, row: usize, col: usize) -> String {
        let rows = self.rows.lock();
        let Some(item) = rows.get(row) else {
            return String::new();
        };
        match col {
            0 => item.name.clone(),
            1 => format_bytes(item.total),
            2 => format_progress(item.done, item.total),
            3 => format_speed(item.speed),
            _ => item.state.clone(),
        }
    }

    fn header(&self, col: usize) -> String {
        ["Имя", "Размер", "Прогресс", "Скорость", "Состояние"][col].to_string()
    }
}

pub fn columns() -> Vec<TableColumn> {
    vec![
        TableColumn::new(28).limits(12, 60),
        TableColumn::new(10).align(Align::Right),
        TableColumn::new(10).align(Align::Right),
        TableColumn::new(12).align(Align::Right),
        TableColumn::new(16).limits(10, 40),
    ]
}

/// Таблица на всё окно, с полосами прокрутки у рамки.
pub fn install_table(window: &mut tvision::Window, rows: Arc<Rows>) -> tvision::ViewId {
    let vertical = window.standard_scroll_bar(true);
    let horizontal = window.standard_scroll_bar(false);
    let mut table = Table::new(window.interior(), Box::new(DownloadModel { rows }), Some(vertical), Some(horizontal))
        .selection(tvision::SelectionMode::Row)
        .sortable(false)
        .striped(true);
    table.set_columns(columns());
    table.vs.grow_mode = tvision::gf::GROW_HI_X | tvision::gf::GROW_HI_Y;
    window.add(table)
}

/// Прямоугольник окна на рабочем столе: верхняя или нижняя доля.
pub fn split_desktop(size: tvision::Point, bottom: bool) -> Rect {
    let log_h = 8.min(size.y / 3).max(5);
    if bottom {
        Rect::new(0, size.y - log_h, size.x, size.y)
    } else {
        Rect::new(0, 0, size.x, (size.y - log_h).max(5))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_size_progress_and_speed() {
        assert_eq!(format_bytes(0), "—");
        assert_eq!(format_bytes(512), "512 Б");
        assert_eq!(format_bytes(1536), "1.5 КБ");
        assert_eq!(format_progress(0, 0), "—");
        assert_eq!(format_progress(1, 2), "50%");
        assert_eq!(format_speed(0), "—");
        assert_eq!(format_speed(1024), "1.0 КБ/с");
    }

    #[test]
    fn prepare_accepts_magnet_and_hash_and_rejects_missing_file() {
        let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567";
        assert_eq!(prepare(magnet).unwrap(), Prepared::Url(magnet.into()));
        assert_eq!(prepare("  MAGNET:?xt=urn:btih:aa  ").unwrap(), Prepared::Url("MAGNET:?xt=urn:btih:aa".into()));
        let hash = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(prepare(hash).unwrap(), Prepared::Url(hash.into()));
        assert!(prepare("").is_err());
        assert!(prepare("нет-такого-файла.torrent").is_err());
    }

    #[test]
    fn prepare_reads_torrent_file() {
        let dir = std::env::temp_dir().join(format!("torrent-client-prepare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.torrent");
        std::fs::write(&path, b"d8:announce0:e").unwrap();
        match prepare(&path.display().to_string()).unwrap() {
            Prepared::File { name, bytes } => {
                assert_eq!(name, "a.torrent");
                assert_eq!(bytes, b"d8:announce0:e");
            }
            Prepared::Url(url) => panic!("ожидался файл, получен {url}"),
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn table_reads_shared_rows() {
        let rows = Rows::shared();
        rows.lock().push(Row { id: 7, name: "Пример".into(), total: 2048, done: 1024, speed: 1024, state: "Загрузка".into() });
        let model = DownloadModel { rows };
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.cell(0, 0), "Пример");
        assert_eq!(model.cell(0, 2), "50%");
        assert_eq!(model.header(4), "Состояние");
    }
}
