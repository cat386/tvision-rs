//! Проверка версии файла на диске перед его заменой.

use super::*;
use std::fs::{File, OpenOptions, TryLockError};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn new_recovery_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{stamp}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

fn recovery_data(path: &Path) -> Result<Option<Json>, String> {
    let text = match std::fs::read_to_string(path) {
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

fn lock_recovery(path: &Path) -> Result<Option<File>, std::io::Error> {
    let file = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    fn absolute(p: &Path) -> PathBuf {
        p.canonicalize().unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(p))
    }
    absolute(a) == absolute(b)
}

impl Ide {
    fn recovery_base(&self) -> Option<PathBuf> {
        if let Some(path) = &self.path {
            Some(append_suffix(path, ".recovery"))
        } else {
            self.settings_path.as_ref().map(|p| p.with_file_name("tvcreator-untitled.recovery"))
        }
    }

    pub(super) fn recovery_path(&self) -> Option<PathBuf> {
        self.recovery_base().map(|base| append_suffix(&base, &format!(".{}", self.recovery_id)))
    }

    fn persist_recovery(&mut self, path: &Path) -> std::io::Result<()> {
        if self.recovery_lock.is_none() {
            let lock = OpenOptions::new().write(true).create_new(true).open(append_suffix(path, ".lock"))?;
            lock.lock()?;
            self.recovery_lock = Some(lock);
        }
        let j = Json::object(vec![
            ("tvcreator_recovery", Json::from_i64(1)),
            ("baseline", self.disk_text.as_deref().map(Json::from_str).unwrap_or(Json::Null)),
            ("form", self.doc.to_json()),
        ]);
        tvision::fileops::write_atomic(path, j.pretty())
    }

    pub(super) fn write_recovery(&mut self, app: &mut Program) -> bool {
        let Some(path) = self.recovery_path() else { return false };
        if let Err(e) = self.persist_recovery(&path) {
            let e = format!("{}: {e}", path.display());
            self.last_message = e.clone();
            app.notify(ToastLevel::Error, "Черновик не записан", &e);
            return false;
        }
        true
    }

    pub(super) fn clear_recovery(&mut self, app: &mut Program) {
        let Some(lock) = self.recovery_lock.take() else { return };
        if let Some(path) = self.recovery_path() {
            Self::remove_recovery(app, &path, Some(lock));
        }
        self.recovery_id = new_recovery_id();
    }

    fn remove_recovery(app: &mut Program, path: &Path, lock: Option<File>) {
        if let Err(e) = std::fs::remove_file(path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                app.notify(ToastLevel::Warning, "Черновик не удалён", &e.to_string());
                return;
            }
        }
        let locked = lock.is_some();
        drop(lock);
        if locked {
            let _ = std::fs::remove_file(append_suffix(path, ".lock"));
        }
    }

    pub(super) fn offer_recovery(&mut self, app: &mut Program) {
        let Some(base) = self.recovery_base() else { return };
        let mut candidates = vec![base.clone()]; // Черновики старых версий.
        let parent = base.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let mut prefix = base.file_name().unwrap_or_default().to_os_string();
        prefix.push(".");
        if let Ok(entries) = std::fs::read_dir(parent) {
            candidates.extend(entries.filter_map(Result::ok).filter_map(|entry| {
                let name = entry.file_name();
                let id = name.as_encoded_bytes().strip_prefix(prefix.as_encoded_bytes())?;
                (!id.is_empty() && id.iter().all(|b| b.is_ascii_digit() || *b == b'-')).then(|| parent.join(name))
            }));
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        for path in candidates {
            // Не предлагать черновик, который ещё принадлежит работающему сеансу.
            let lock = if path == base {
                None
            } else {
                match lock_recovery(&append_suffix(&path, ".lock")) {
                    Ok(Some(lock)) => Some(lock),
                    Ok(None) => continue,
                    Err(e) => {
                        self.error(app, &format!("{}: {e}", path.display()));
                        continue;
                    }
                }
            };
            let j = match recovery_data(&path) {
                Ok(Some(j)) => j,
                Ok(None) => continue,
                Err(e) => {
                    self.error(app, &e);
                    continue;
                }
            };
            let doc = match j.get("form").ok_or_else(|| "В черновике нет формы".to_string()).and_then(FormDoc::from_json) {
                Ok(doc) => doc,
                Err(e) => {
                    self.error(app, &e);
                    continue;
                }
            };
            if doc == self.doc {
                Self::remove_recovery(app, &path, lock);
                continue;
            }
            let answer = message_box(
                app,
                &format!(
                    "Найден черновик «{}».\n{}\nДа — восстановить, Нет — удалить, Esc — оставить на потом.",
                    doc.title,
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
                mf::CONFIRMATION | mf::YES_NO_CANCEL,
            );
            if answer == cm::YES {
                self.checkpoint();
                self.doc = doc;
                self.disk_text = j.get("baseline").and_then(Json::as_str).map(str::to_string);
                self.sel = Sel::Form;
                // Старый черновик можно убрать только после успешной записи нового.
                if self.changed(app) {
                    Self::remove_recovery(app, &path, lock);
                }
                return;
            }
            if answer == cm::NO {
                Self::remove_recovery(app, &path, lock);
            }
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
