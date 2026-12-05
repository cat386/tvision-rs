//! Записи панели: вид и класс файла (для цвета), запись `PanelEntry`
//! и порядок сортировки `SortMode`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Вид записи.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// `..` — выход наверх.
    Parent,
    Dir,
    File,
    /// Символическая ссылка (`to_dir` — указывает на каталог).
    Link {
        to_dir: bool,
    },
    /// Устройство, канал, сокет…
    Other,
}

/// Класс файла для раскраски (как раздел `[Files]` в `lfm.ini`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileClass {
    Normal = 0,
    Dir,
    Exec,
    Link,
    Archive,
    Image,
    Audio,
    Video,
    Document,
    Source,
    Data,
    Temp,
}

/// Число классов (размер таблицы цветов).
pub const FILE_CLASSES: usize = 12;

/// Расширения по классам.
const EXTENSIONS: &[(FileClass, &[&str])] = &[
    (
        FileClass::Archive,
        &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "tbz", "xz", "txz", "lz", "lz4", "zst", "arj", "lzh", "cab", "deb", "rpm", "jar", "iso"],
    ),
    (FileClass::Image, &["png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp", "svg", "ico", "psd", "xcf", "pcx", "tga"]),
    (FileClass::Audio, &["mp3", "ogg", "oga", "flac", "wav", "aac", "m4a", "opus", "wma", "mid", "mod"]),
    (FileClass::Video, &["mp4", "mkv", "avi", "mov", "webm", "wmv", "mpg", "mpeg", "flv", "m4v"]),
    (
        FileClass::Document,
        &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "epub", "fb2", "djvu", "tex"],
    ),
    (
        FileClass::Source,
        &[
            "rs", "c", "h", "cpp", "hpp", "cc", "py", "pas", "pp", "go", "java", "kt", "js", "ts", "sh", "bat", "ps1", "lua", "rb", "pl", "asm",
            "cs", "swift", "zig", "toml", "mk", "cmake",
        ],
    ),
    (FileClass::Data, &["json", "xml", "yaml", "yml", "csv", "ini", "cfg", "conf", "db", "sqlite", "sql", "log", "dat", "html", "htm", "css"]),
    (FileClass::Temp, &["bak", "tmp", "temp", "swp", "old", "orig", "o", "obj", "pyc", "class"]),
];

/// Класс по имени файла (по расширению, без учёта регистра).
pub fn class_by_name(name: &str) -> FileClass {
    if name.ends_with('~') {
        return FileClass::Temp;
    }
    let ext = match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => return FileClass::Normal,
    };
    for (c, list) in EXTENSIONS {
        if list.contains(&ext.as_str()) {
            return *c;
        }
    }
    FileClass::Normal
}

/// Файл в панели.
#[derive(Clone, Debug)]
pub struct PanelEntry {
    /// Показываемое имя (в виртуальной панели — путь относительно её корня).
    pub name: String,
    /// Полный путь.
    pub path: PathBuf,
    pub kind: FileKind,
    /// Размер в байтах (у каталогов — 0 или посчитанный).
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Права Unix (`0o755`); на Windows — 0o444 для «только чтение», иначе 0o666.
    pub mode: u32,
    pub executable: bool,
    pub hidden: bool,
}

impl PanelEntry {
    /// Запись по пути (`name` — что показывать).
    pub fn from_path(path: &Path, name: &str) -> PanelEntry {
        let lmd = path.symlink_metadata();
        let mut e = PanelEntry {
            name: name.to_string(),
            path: path.to_path_buf(),
            kind: FileKind::Other,
            size: 0,
            modified: None,
            mode: 0,
            executable: false,
            hidden: name.starts_with('.') && name != "..",
        };
        let lmd = match lmd {
            Ok(m) => m,
            Err(_) => return e,
        };
        let ft = lmd.file_type();
        let md = if ft.is_symlink() { path.metadata().unwrap_or_else(|_| lmd.clone()) } else { lmd.clone() };
        e.kind = if ft.is_symlink() {
            FileKind::Link { to_dir: md.is_dir() }
        } else if ft.is_dir() {
            FileKind::Dir
        } else if ft.is_file() {
            FileKind::File
        } else {
            FileKind::Other
        };
        if !md.is_dir() {
            e.size = md.len();
        }
        e.modified = lmd.modified().ok();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            e.mode = lmd.permissions().mode() & 0o7777;
            e.executable = md.is_file() && md.permissions().mode() & 0o111 != 0;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            e.mode = if lmd.permissions().readonly() { 0o444 } else { 0o666 };
            e.hidden |= lmd.file_attributes() & 0x2 != 0;
            let ext = name.rsplit_once('.').map(|(_, x)| x.to_lowercase()).unwrap_or_default();
            e.executable = md.is_file() && ["exe", "com", "bat", "cmd", "ps1", "msi"].contains(&ext.as_str());
        }
        #[cfg(not(any(unix, windows)))]
        {
            e.mode = if lmd.permissions().readonly() { 0o444 } else { 0o666 };
        }
        e
    }

    pub(super) fn parent(path: &Path) -> PanelEntry {
        PanelEntry {
            name: "..".into(),
            path: path.to_path_buf(),
            kind: FileKind::Parent,
            size: 0,
            modified: None,
            mode: 0,
            executable: false,
            hidden: false,
        }
    }

    /// Каталог (в том числе `..` и ссылка на каталог).
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, FileKind::Dir | FileKind::Parent | FileKind::Link { to_dir: true })
    }

    pub fn is_parent(&self) -> bool {
        self.kind == FileKind::Parent
    }

    /// Расширение (без точки, в нижнем регистре).
    pub fn extension(&self) -> String {
        if self.is_dir() {
            return String::new();
        }
        match self.name.rsplit_once('.') {
            Some((stem, e)) if !stem.is_empty() && !stem.ends_with('/') => e.to_lowercase(),
            _ => String::new(),
        }
    }

    /// Класс для раскраски.
    pub fn class(&self) -> FileClass {
        match self.kind {
            FileKind::Parent | FileKind::Dir => FileClass::Dir,
            FileKind::Link { .. } => FileClass::Link,
            _ if self.executable => FileClass::Exec,
            _ => class_by_name(&self.name),
        }
    }

    /// Права строкой: `rwxr-xr-x` (Unix) или `rw`/`r-` (Windows).
    pub fn perms_string(&self) -> String {
        if cfg!(unix) {
            let m = self.mode;
            let bit = |b: u32, c: char| if m & b != 0 { c } else { '-' };
            [
                bit(0o400, 'r'),
                bit(0o200, 'w'),
                bit(0o100, 'x'),
                bit(0o040, 'r'),
                bit(0o020, 'w'),
                bit(0o010, 'x'),
                bit(0o004, 'r'),
                bit(0o002, 'w'),
                bit(0o001, 'x'),
            ]
            .iter()
            .collect()
        } else {
            let mut s = String::from(if self.mode & 0o200 != 0 { "rw" } else { "r-" });
            if self.hidden {
                s.push('h');
            }
            s
        }
    }
}

/// Порядок файлов.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Name,
    Ext,
    Size,
    Time,
    /// Как вернула файловая система.
    Unsorted,
}

impl SortMode {
    /// Буква в рамке панели.
    pub fn letter(self) -> char {
        match self {
            SortMode::Name => 'n',
            SortMode::Ext => 'e',
            SortMode::Size => 's',
            SortMode::Time => 't',
            SortMode::Unsorted => 'u',
        }
    }

    pub const ALL: [SortMode; 5] = [SortMode::Name, SortMode::Ext, SortMode::Size, SortMode::Time, SortMode::Unsorted];
}
