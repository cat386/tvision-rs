//! Настройки программы: тема, цвета терминала, узор фона, язык,
//! расположение окон, мышь — в файле рядом с исполнимым файлом, и
//! стандартный диалог «Настройки».
//!
//! Обычный порядок работы:
//!
//! ```ignore
//! use tvision::settings::{settings_dialog, Settings};
//!
//! fn main() -> std::io::Result<()> {
//!     // 1. Прочитать настройки (нет файла — настройки по умолчанию).
//!     let path = Settings::default_path();          // моя_программа.settings.json рядом с .exe
//!     let mut settings = Settings::load_or_default(&path);
//!     settings.apply_language();                    // до создания меню: от языка зависят надписи
//!     let mut app = Program::with_terminal(Some(menu()), Some(status()))?;
//!     settings.apply(&mut app);                     // тема, цвета, фон, мышь
//!     open_my_windows(&mut app);
//!     settings.restore_windows(&mut app);           // окна — туда, где были
//!     app.run(&mut handler);
//!     // 2. При выходе запомнить, где стояли окна.
//!     settings.capture_windows(&app);
//!     let _ = settings.save(&path);
//!     Ok(())
//! }
//!
//! // 3. Пункт меню «Настройки…»:
//! if settings_dialog(app, &mut settings) {         // OK — всё уже применено
//!     let _ = settings.save(&path);
//! }
//! ```
//!
//! Файл — JSON, его можно править руками:
//!
//! ```json
//! {
//!   "tvsettings": 1,
//!   "theme": "themes/sea.tvtheme",
//!   "colors": "auto",
//!   "pattern": "░",
//!   "language": "ru",
//!   "windows_at_start": "restore",
//!   "tile_columns_first": false,
//!   "reverse_buttons": false,
//!   "double_click_ms": 400,
//!   "windows": [ {"key": "1", "bounds": [0, 0, 60, 18], "zoomed": false} ],
//!   "extra": { "свои": "настройки программы" }
//! }
//! ```
//!
//! Тема: `""` — стандартные цвета, `"builtin:classic"` (`gruvbox`,
//! `blackwhite`, `monochrome`) — встроенная, иначе путь к `.tvtheme`;
//! относительный путь отсчитывается от каталога программы.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::color::{palettes, set_color_mode, ColorMode};
use crate::geometry::{Point, Rect};
use crate::json::{parse_json, Json};
use crate::locale::{self, tr, Language};
use crate::theme::{find_themes, Base, Theme};
use crate::view::View;
use crate::widgets::Window;
use crate::Program;

/// Переменная окружения: путь к файлу настроек вместо файла рядом с
/// программой (для тестов и переносных установок).
pub const SETTINGS_ENV: &str = "TVISION_SETTINGS";

/// Версия формата файла.
pub const FORMAT_VERSION: i64 = 1;

/// Узоры фона, которые предлагает диалог.
pub const PATTERNS: [char; 4] = ['░', '▒', '▓', ' '];

/// Перечисление настройки с ключами для файла: `ALL`, `key()`,
/// `from_key()`.
macro_rules! choice_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident => $k:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub enum $name {
            $($(#[$vm])* $v),+
        }

        impl $name {
            /// Все значения по порядку (как в диалоге).
            pub const ALL: &'static [$name] = &[$($name::$v),+];

            /// Значение в файле.
            pub fn key(self) -> &'static str {
                match self {
                    $($name::$v => $k),+
                }
            }

            pub fn from_key(s: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.key() == s)
            }

            /// Номер в [`Self::ALL`] (для переключателей диалога).
            fn index(self) -> u32 {
                Self::ALL.iter().position(|v| *v == self).unwrap_or(0) as u32
            }

            /// Значение по номеру; за пределами — последнее.
            fn at(i: usize) -> Self {
                Self::ALL[i.min(Self::ALL.len() - 1)]
            }
        }
    };
}

choice_enum! {
    /// Язык надписей.
    LanguageChoice {
        /// По переменным окружения `LC_ALL`, `LC_MESSAGES`, `LANG`.
        #[default]
        System => "system",
        En => "en",
        Ru => "ru",
    }
}

impl LanguageChoice {
    /// Какой язык получится.
    pub fn language(self) -> Language {
        match self {
            LanguageChoice::En => Language::En,
            LanguageChoice::Ru => Language::Ru,
            LanguageChoice::System => system_language(),
        }
    }
}

/// Язык системы по переменным окружения (первая непустая из `LC_ALL`,
/// `LC_MESSAGES`, `LANG`): `ru…` — русский, иначе английский.
pub fn system_language() -> Language {
    for v in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(s) = std::env::var(v) {
            if !s.is_empty() {
                return if s.to_ascii_lowercase().starts_with("ru") { Language::Ru } else { Language::En };
            }
        }
    }
    Language::En
}

choice_enum! {
    /// Сколько цветов у терминала.
    ColorChoice {
        /// Определить по терминалу ([`crate::color::detect_color_mode`]).
        #[default]
        Auto => "auto",
        Colors16 => "16",
        Colors256 => "256",
        TrueColor => "truecolor",
    }
}

impl ColorChoice {
    fn mode(self) -> Option<ColorMode> {
        match self {
            ColorChoice::Auto => None,
            ColorChoice::Colors16 => Some(ColorMode::Ansi16),
            ColorChoice::Colors256 => Some(ColorMode::Xterm256),
            ColorChoice::TrueColor => Some(ColorMode::TrueColor),
        }
    }
}

choice_enum! {
    /// Как расставить окна при запуске.
    WindowsAtStart {
        /// Как стояли при выходе.
        #[default]
        Restore => "restore",
        /// Каскадом.
        Cascade => "cascade",
        /// Мозаикой.
        Tile => "tile",
        /// Как их открывает программа (ничего не менять).
        AsProgram => "program",
    }
}

/// Где стояло окно.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowPlace {
    /// Ключ окна (см. [`Settings::capture_windows_with`]); по умолчанию —
    /// номер окна, а у окон без номера — заголовок.
    pub key: String,
    /// Границы в обычном виде (у распахнутого — те, к которым оно вернётся).
    pub bounds: Rect,
    /// Окно было распахнуто.
    pub zoomed: bool,
}

/// Все настройки.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Тема: `""` — стандартные цвета, `builtin:…` или путь к `.tvtheme`.
    pub theme: String,
    pub colors: ColorChoice,
    /// Узор рабочего стола.
    pub pattern: char,
    pub language: LanguageChoice,
    pub windows_at_start: WindowsAtStart,
    /// Мозаика сначала по столбцам ([`crate::widgets::desktop::Desktop::tile_columns_first`]).
    pub tile_columns_first: bool,
    /// Поменять местами кнопки мыши.
    pub reverse_buttons: bool,
    /// Интервал двойного щелчка, мс.
    pub double_click_ms: u32,
    /// Где стояли окна.
    pub windows: Vec<WindowPlace>,
    /// Свои настройки программы: [`Settings::get`], [`Settings::set`].
    pub extra: Vec<(String, Json)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: String::new(),
            colors: ColorChoice::Auto,
            pattern: '░',
            language: LanguageChoice::System,
            windows_at_start: WindowsAtStart::Restore,
            tile_columns_first: false,
            reverse_buttons: false,
            double_click_ms: crate::program::DOUBLE_CLICK.as_millis() as u32,
            windows: Vec::new(),
            extra: Vec::new(),
        }
    }
}

// ----------------------------------------------------------------------
// Файл
// ----------------------------------------------------------------------

/// Каталог исполнимого файла.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}

/// Путь относительно каталога программы (абсолютный — как есть).
pub fn exe_relative(p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.is_absolute() {
        return p;
    }
    exe_dir().map(|d| d.join(&p)).unwrap_or(p)
}

mod apply;
mod dialog;
mod storage;
#[cfg(test)]
mod tests;

pub use apply::{available_themes, resolve_theme, standard_palette, theme_dirs};
pub use dialog::{settings_dialog, settings_dialog_with};
