//! Файл настроек, JSON и дополнительные значения приложения.

use super::*;

impl Settings {
    /// Файл настроек: `<имя программы>.settings.json` в каталоге
    /// исполнимого файла (`D:\prog\app.exe` → `D:\prog\app.settings.json`).
    /// Переменная окружения [`SETTINGS_ENV`] задаёт другой путь.
    pub fn default_path() -> PathBuf {
        if let Ok(p) = std::env::var(SETTINGS_ENV) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
        let exe = std::env::current_exe().ok();
        let stem = exe.as_ref().and_then(|e| e.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "tvision".into());
        let name = format!("{}.settings.json", stem);
        match exe_dir() {
            Some(d) => d.join(name),
            None => PathBuf::from(name),
        }
    }

    /// Прочитать файл. Неизвестные и испорченные поля — по умолчанию.
    pub fn load(path: impl AsRef<Path>) -> Result<Settings, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        Settings::parse(&text).map_err(|e| format!("{}: {}", path.display(), e))
    }

    /// Прочитать; нет файла или он испорчен — настройки по умолчанию.
    pub fn load_or_default(path: impl AsRef<Path>) -> Settings {
        Settings::load(path).unwrap_or_default()
    }

    /// Прочитать; нет файла или он испорчен — `fallback` (например,
    /// настройки по умолчанию с русским языком).
    pub fn load_or(path: impl AsRef<Path>, fallback: Settings) -> Settings {
        Settings::load(path).unwrap_or(fallback)
    }

    /// Записать (каталог создаётся). Запись атомарная: при сбое прежний
    /// файл остаётся целым ([`crate::fileops::write_atomic`]).
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        if let Some(d) = path.parent() {
            if !d.as_os_str().is_empty() {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {}", d.display(), e))?;
            }
        }
        crate::fileops::write_atomic(path, self.to_text()).map_err(|e| format!("{}: {}", path.display(), e))
    }

    /// Текст файла.
    pub fn to_text(&self) -> String {
        self.to_json().pretty() + "\n"
    }

    pub fn parse(text: &str) -> Result<Settings, String> {
        let j = parse_json(text).map_err(|e| e.to_string())?;
        if j.as_object().is_none() {
            return Err("ожидался объект JSON".into());
        }
        Ok(Settings::from_json(&j))
    }

    pub fn to_json(&self) -> Json {
        let windows = self
            .windows
            .iter()
            .map(|w| {
                let b = w.bounds;
                Json::object(vec![
                    ("key", Json::from_str(&w.key)),
                    (
                        "bounds",
                        Json::Arr(vec![
                            Json::from_i64(b.a.x as i64),
                            Json::from_i64(b.a.y as i64),
                            Json::from_i64(b.b.x as i64),
                            Json::from_i64(b.b.y as i64),
                        ]),
                    ),
                    ("zoomed", Json::Bool(w.zoomed)),
                ])
            })
            .collect();
        Json::object(vec![
            ("tvsettings", Json::from_i64(FORMAT_VERSION)),
            ("theme", Json::from_str(&self.theme)),
            ("colors", Json::from_str(self.colors.key())),
            ("pattern", Json::from_str(&self.pattern.to_string())),
            ("language", Json::from_str(self.language.key())),
            ("windows_at_start", Json::from_str(self.windows_at_start.key())),
            ("tile_columns_first", Json::Bool(self.tile_columns_first)),
            ("reverse_buttons", Json::Bool(self.reverse_buttons)),
            ("double_click_ms", Json::from_i64(self.double_click_ms as i64)),
            ("windows", Json::Arr(windows)),
            ("extra", Json::Obj(self.extra.clone())),
        ])
    }

    /// Из JSON; чего нет или что не читается — по умолчанию.
    pub fn from_json(j: &Json) -> Settings {
        let d = Settings::default();
        let s = |k: &str| j.get(k).and_then(Json::as_str);
        let b = |k: &str, def: bool| j.get(k).and_then(Json::as_bool).unwrap_or(def);
        let windows = j
            .get("windows")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|w| {
                let key = w.get("key")?.as_str()?.to_string();
                let r: Vec<i32> = w.get("bounds")?.as_array()?.iter().filter_map(|n| n.as_i64()).map(|n| n as i32).collect();
                if r.len() != 4 || r[2] <= r[0] || r[3] <= r[1] {
                    return None;
                }
                Some(WindowPlace { key, bounds: Rect::new(r[0], r[1], r[2], r[3]), zoomed: w.get("zoomed").and_then(Json::as_bool).unwrap_or(false) })
            })
            .collect();
        Settings {
            theme: s("theme").unwrap_or("").to_string(),
            colors: s("colors").and_then(ColorChoice::from_key).unwrap_or(d.colors),
            pattern: s("pattern").and_then(|p| p.chars().next()).unwrap_or(d.pattern),
            language: s("language").and_then(LanguageChoice::from_key).unwrap_or(d.language),
            windows_at_start: s("windows_at_start").and_then(WindowsAtStart::from_key).unwrap_or(d.windows_at_start),
            tile_columns_first: b("tile_columns_first", d.tile_columns_first),
            reverse_buttons: b("reverse_buttons", d.reverse_buttons),
            double_click_ms: j.get("double_click_ms").and_then(Json::as_i64).map(|n| n.clamp(50, 5000) as u32).unwrap_or(d.double_click_ms),
            windows,
            extra: j.get("extra").and_then(Json::as_object).map(|o| o.to_vec()).unwrap_or_default(),
        }
    }

    // ---------- свои настройки программы ----------

    /// Своя настройка программы.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.extra.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Записать свою настройку (заменяет прежнее значение).
    pub fn set(&mut self, key: &str, value: Json) {
        match self.extra.iter_mut().find(|(k, _)| k == key) {
            Some(e) => e.1 = value,
            None => self.extra.push((key.to_string(), value)),
        }
    }
}
