//! Применение настроек, размещение окон и поиск тем.

use super::*;

impl Settings {
    // ---------- применить ----------

    /// Включить язык. Вызывайте до создания меню и окон: их надписи
    /// обычно выбираются по [`locale::language`].
    pub fn apply_language(&self) {
        locale::set_language(self.language.language());
    }

    /// Применить всё, кроме расположения окон: язык, цвета терминала,
    /// тему, узор фона, мышь, мозаику. Тему, которая не читается,
    /// пропускает (цвета стандартные) и возвращает ошибку текстом.
    pub fn apply(&self, app: &mut Program) -> Result<(), String> {
        self.apply_language();
        set_color_mode(self.colors.mode());
        let res = match resolve_theme(&self.theme) {
            Ok(Some(t)) => {
                app.set_theme(&t);
                Ok(())
            }
            Ok(None) => {
                app.palette = standard_palette();
                Ok(())
            }
            Err(e) => {
                app.palette = standard_palette();
                Err(e)
            }
        };
        app.desktop_mut().set_pattern(self.pattern);
        app.desktop_mut().tile_columns_first = self.tile_columns_first;
        app.reverse_buttons = self.reverse_buttons;
        app.double_delay = Duration::from_millis(self.double_click_ms as u64);
        res
    }

    // ---------- окна ----------

    /// Ключ окна по умолчанию: номер (`"1"`…), а у окон без номера —
    /// заголовок.
    pub fn default_window_key(w: &Window) -> Option<String> {
        if w.number > 0 {
            Some(w.number.to_string())
        } else if !w.title.is_empty() {
            Some(w.title.clone())
        } else {
            None
        }
    }

    /// Запомнить, где стоят окна рабочего стола (ключ —
    /// [`Settings::default_window_key`]). Окна, которых сейчас нет,
    /// остаются в списке с прежним местом.
    pub fn capture_windows(&mut self, app: &Program) {
        self.capture_windows_with(app, Settings::default_window_key);
    }

    /// То же со своим ключом: например, по имени файла у окон редактора.
    /// `None` — окно не запоминать.
    pub fn capture_windows_with(&mut self, app: &Program, key: impl Fn(&Window) -> Option<String>) {
        let mut now: Vec<WindowPlace> = Vec::new();
        for v in &app.desktop().group.children {
            let Some(w) = v.as_window() else { continue };
            if !w.group.vs.is_visible() {
                continue;
            }
            let Some(k) = key(w) else { continue };
            if let Some(i) = now.iter().position(|p| p.key == k) {
                now.remove(i); // одинаковые ключи — запоминается верхнее окно
            }
            now.push(WindowPlace { key: k, bounds: w.normal_bounds(), zoomed: w.is_zoomed() });
        }
        // Сначала открытые окна (снизу вверх, как лежат на столе), потом прежние.
        for old in self.windows.drain(..) {
            if !now.iter().any(|p| p.key == old.key) {
                now.push(old);
            }
        }
        self.windows = now;
    }

    /// Место окна по ключу.
    pub fn window(&self, key: &str) -> Option<&WindowPlace> {
        self.windows.iter().find(|w| w.key == key)
    }

    /// Расставить окна рабочего стола по [`Settings::windows_at_start`].
    pub fn restore_windows(&self, app: &mut Program) {
        self.restore_windows_with(app, Settings::default_window_key);
    }

    pub fn restore_windows_with(&self, app: &mut Program, key: impl Fn(&Window) -> Option<String>) {
        let ext = app.desktop().group.vs.extent();
        match self.windows_at_start {
            WindowsAtStart::AsProgram => {}
            WindowsAtStart::Cascade => app.desktop_mut().cascade(ext),
            WindowsAtStart::Tile => app.desktop_mut().tile(ext),
            WindowsAtStart::Restore => {
                for v in app.desktop_mut().group.children.iter_mut() {
                    let Some(k) = v.as_window().and_then(&key) else { continue };
                    if let Some(p) = self.window(&k) {
                        place(v.as_mut(), p, ext.b);
                    }
                }
            }
        }
    }

    /// Поставить окно на запомненное место перед `insert_window` (для
    /// окон, которые открываются по ходу работы). `true` — место нашлось.
    pub fn place_window(&self, app: &Program, w: &mut dyn View) -> bool {
        self.place_window_with(app, w, Settings::default_window_key)
    }

    pub fn place_window_with(&self, app: &Program, w: &mut dyn View, key: impl Fn(&Window) -> Option<String>) -> bool {
        let size = app.desktop().group.vs.size;
        match w.as_window().and_then(key).and_then(|k| self.window(&k).cloned()) {
            Some(p) => {
                place(w, &p, size);
                true
            }
            None => false,
        }
    }
}

/// Поставить окно: границы подгоняются к рабочему столу (терминал мог
/// стать меньше), распахнутое распахивается.
fn place(v: &mut dyn View, p: &WindowPlace, desk: Point) {
    let (min, max) = v.size_limits(desk);
    let w = p.bounds.width().clamp(min.x, max.x.max(min.x)).min(desk.x.max(min.x));
    let h = p.bounds.height().clamp(min.y, max.y.max(min.y)).min(desk.y.max(min.y));
    let x = p.bounds.a.x.clamp(0, (desk.x - w).max(0));
    let y = p.bounds.a.y.clamp(0, (desk.y - h).max(0));
    v.change_bounds(Rect::new(x, y, x + w, y + h));
    if let Some(win) = v.as_window_mut() {
        if p.zoomed != win.is_zoomed() {
            win.zoom(desk);
        }
    }
}

// ----------------------------------------------------------------------
// Темы
// ----------------------------------------------------------------------

/// Стандартная палитра — как у [`Program::with_terminal`]: gruvbox, а в 16
/// цветах — классическая.
pub fn standard_palette() -> Vec<crate::color::Attr> {
    if crate::color::color_mode() == ColorMode::Ansi16 {
        palettes::APP_COLOR.to_vec()
    } else {
        palettes::GRUVBOX.to_vec()
    }
}

/// Тема по значению из настроек: `Ok(None)` — стандартные цвета.
pub fn resolve_theme(key: &str) -> Result<Option<Theme>, String> {
    if key.is_empty() {
        return Ok(None);
    }
    if let Some(b) = key.strip_prefix("builtin:") {
        return Base::from_key(b).map(|b| Some(Theme::builtin(b))).ok_or_else(|| format!("нет встроенной темы «{}»", b));
    }
    Theme::load(exe_relative(key)).map(Some)
}

/// Каталоги с темами: `themes/` рядом с программой и `themes/` текущего
/// каталога (существующие, без повторов).
pub fn theme_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in [exe_dir().map(|d| d.join("themes")), Some(PathBuf::from("themes"))].into_iter().flatten() {
        if let Ok(c) = d.canonicalize() {
            if c.is_dir() && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// Темы для диалога: (значение для [`Settings::theme`], тема). Сначала
/// темы из каталогов, потом встроенные, которых среди них нет. Пути
/// внутри каталога программы записываются относительными — настройки
/// переезжают вместе с программой.
pub fn available_themes(dirs: &[PathBuf]) -> Vec<(String, Theme)> {
    let exe = exe_dir().and_then(|d| d.canonicalize().ok());
    let mut out: Vec<(String, Theme)> = Vec::new();
    for d in dirs {
        for (p, t) in find_themes(d).0 {
            if out.iter().any(|(_, x)| x.palette == t.palette && x.name == t.name) {
                continue;
            }
            let key = match exe.as_ref().and_then(|e| p.strip_prefix(e).ok()) {
                Some(rel) => rel.to_string_lossy().replace('\\', "/"),
                None => p.to_string_lossy().into_owned(),
            };
            out.push((key, t));
        }
    }
    for b in Base::ALL {
        let t = Theme::builtin(b);
        if !out.iter().any(|(_, x)| x.palette == t.palette) {
            out.push((format!("builtin:{}", b.key()), t));
        }
    }
    out
}
