//! Проверка версии файла на диске перед его заменой.

use super::*;

pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    fn absolute(p: &Path) -> PathBuf {
        p.canonicalize().unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(p))
    }
    absolute(a) == absolute(b)
}

impl Ide {
    pub(super) fn recovery_path(&self) -> Option<PathBuf> {
        if let Some(path) = &self.path {
            let mut name = path.as_os_str().to_os_string();
            name.push(".recovery");
            Some(name.into())
        } else {
            self.settings_path.as_ref().map(|p| p.with_file_name("tvcreator-untitled.recovery"))
        }
    }

    fn recovery_data(&self) -> Result<Option<Json>, String> {
        let Some(path) = self.recovery_path() else { return Ok(None) };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let j = tvision::json::parse_json(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if j.get("tvcreator_recovery").and_then(Json::as_i64) != Some(1) {
            return Err(format!("{}: неизвестный файл восстановления; он оставлен без изменений", path.display()));
        }
        Ok(Some(j))
    }

    pub(super) fn write_recovery(&mut self, app: &mut Program) {
        let Some(path) = self.recovery_path() else { return };
        let result = self.recovery_data().and_then(|_| {
            let j = Json::object(vec![
                ("tvcreator_recovery", Json::from_i64(1)),
                ("baseline", self.disk_text.as_deref().map(Json::from_str).unwrap_or(Json::Null)),
                ("form", self.doc.to_json()),
            ]);
            tvision::fileops::write_atomic(&path, j.pretty()).map_err(|e| format!("{}: {e}", path.display()))
        });
        if let Err(e) = result {
            self.last_message = e.clone();
            app.notify(ToastLevel::Error, "Черновик не записан", &e);
        }
    }

    pub(super) fn clear_recovery(&self, app: &mut Program) {
        if matches!(self.recovery_data(), Ok(Some(_))) {
            if let Some(path) = self.recovery_path() {
                if let Err(e) = std::fs::remove_file(path) {
                    app.notify(ToastLevel::Warning, "Черновик не удалён", &e.to_string());
                }
            }
        }
    }

    pub(super) fn restore_recovery(&mut self, app: &mut Program) -> Result<(), String> {
        let j = self.recovery_data()?.ok_or("Нет черновика")?;
        let doc = FormDoc::from_json(j.get("form").ok_or("В черновике нет формы")?)?;
        self.checkpoint();
        self.doc = doc;
        self.disk_text = j.get("baseline").and_then(Json::as_str).map(str::to_string);
        self.sel = Sel::Form;
        self.changed(app);
        Ok(())
    }

    pub(super) fn offer_recovery(&mut self, app: &mut Program) {
        match self.recovery_data() {
            Ok(Some(j)) => {
                if j.get("form").and_then(|j| FormDoc::from_json(j).ok()).as_ref() == Some(&self.doc) {
                    self.clear_recovery(app);
                    return;
                }
                let answer = message_box(
                    app,
                    "Найден черновик после незавершённой работы.\nВосстановить?\nДа — восстановить, Нет — удалить черновик, Esc — оставить на потом.",
                    mf::CONFIRMATION | mf::YES_NO_CANCEL,
                );
                if answer == cm::YES {
                    if let Err(e) = self.restore_recovery(app) {
                        self.error(app, &e);
                    }
                } else if answer == cm::NO {
                    self.clear_recovery(app);
                }
            }
            Err(e) => self.error(app, &e),
            _ => {}
        }
    }

    pub(super) fn confirm_write(&mut self, app: &mut Program, path: &Path) -> bool {
        let current = match std::fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                self.error(app, &format!("{}: {e}", path.display()));
                return false;
            }
        };
        let same = self.path.as_deref().is_some_and(|p| same_path(p, path));
        let conflict = if same { current != self.disk_text } else { current.is_some() };
        if !conflict {
            return true;
        }
        let why = if same {
            "Файл изменён или удалён другой программой."
        } else {
            "Файл уже существует."
        };
        message_box(app, &format!("{why}\n{}\nЗаменить его текущей формой?", path.display()), mf::WARNING | mf::YES_NO_CANCEL) == cm::YES
    }
}
