//! Каталог загрузок в JSON рядом с исполнимым файлом.
//!
//! `torrent-client.exe` → `torrent-client.json` в том же каталоге.
//! Другой путь можно передать первым аргументом командной строки.

use std::path::{Path, PathBuf};

use tvision::fileops::write_atomic;
use tvision::json::{parse_json, Json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub download_dir: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { download_dir: default_download_dir() }
    }
}

impl Settings {
    /// `<каталог программы>/torrent-client.json`.
    pub fn default_path() -> PathBuf {
        tvision::settings::exe_dir().unwrap_or_else(|| PathBuf::from(".")).join("torrent-client.json")
    }

    /// Каталог состояния сессии librqbit — рядом с файлом настроек, не внутри загрузок.
    pub fn session_dir(settings_path: &Path) -> PathBuf {
        let parent = settings_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        parent.join("torrent-client.session")
    }

    /// Нет файла — настройки по умолчанию. Испорченный файл не подменяется молча.
    pub fn read(path: &Path) -> Result<Settings, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Settings, String> {
        let json = parse_json(text).map_err(|e| e.to_string())?;
        if json.as_object().is_none() {
            return Err("ожидался объект JSON".into());
        }
        let dir = json.get("download_dir").and_then(Json::as_str).unwrap_or("");
        if dir.is_empty() {
            return Ok(Settings::default());
        }
        Ok(Settings { download_dir: PathBuf::from(dir) })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let dir = path_str(&self.download_dir)?;
        let text = Json::object(vec![("download_dir", Json::from_str(dir))]).pretty() + "\n";
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
        }
        write_atomic(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map(|dir| dir.join(path)).unwrap_or_else(|_| path.to_path_buf())
    }
}

pub fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str().ok_or_else(|| format!("Путь не в Unicode: {}", path.display()))
}

fn default_download_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    if let Some(home) = home {
        for name in ["Downloads", "downloads"] {
            let dir = PathBuf::from(&home).join(name);
            if dir.is_dir() {
                return dir;
            }
        }
    }
    tvision::settings::exe_dir().unwrap_or_else(|| PathBuf::from(".")).join("downloads")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("torrent-client-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("torrent-client.json");
        assert!(Settings::read(&path).is_ok());
        let settings = Settings { download_dir: dir.join("files") };
        settings.save(&path).unwrap();
        assert_eq!(Settings::read(&path).unwrap(), settings);
        std::fs::write(&path, "[]").unwrap();
        assert!(Settings::read(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[]");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn empty_download_dir_uses_default() {
        let settings = Settings::parse("{\"download_dir\":\"\"}").unwrap();
        assert!(!settings.download_dir.as_os_str().is_empty());
    }
}
