//! Файловые операции для файловых менеджеров: копирование, перенос и
//! удаление в отдельном потоке — с прогрессом и отменой.
//!
//! В lfm такие операции выполнялись в дочернем процессе (`fork`), а
//! родитель рисовал прогресс и останавливал потомка сигналами. Здесь — поток
//! и общая структура [`JobProgress`]: так работает и на Windows.
//!
//! ```ignore
//! let job = FileJob::start(JobKind::Copy, vec![src], Some(dest_dir), Conflict::Overwrite);
//! // в цикле интерфейса (например, в exec_dialog_idle):
//! let p = job.progress();
//! bar.set_value(p.percent() as i64);
//! if p.finished { /* показать p.errors */ }
//! ```
//!
//! Правила назначения (`dest`) — как у `cp`/`mv`:
//! * `dest` — существующий каталог: источники кладутся **внутрь** него;
//! * иначе (один источник) — `dest` — новое имя.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Вид операции.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Copy,
    Move,
    Delete,
}

/// Что делать, если файл назначения уже есть.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Заменить.
    Overwrite,
    /// Пропустить файл.
    Skip,
}

/// Состояние операции (копия для интерфейса — [`FileJob::progress`]).
#[derive(Clone, Debug, Default)]
pub struct JobProgress {
    /// Идёт подсчёт объёма (до начала работы).
    pub counting: bool,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub total_files: u64,
    pub done_files: u64,
    /// Текущий файл.
    pub current: String,
    /// Ошибки: «путь: описание».
    pub errors: Vec<String>,
    /// Пропущенные (уже существующие) файлы.
    pub skipped: u64,
    pub finished: bool,
    pub cancelled: bool,
}

impl JobProgress {
    /// Готовность в процентах (по байтам; для удаления — по файлам).
    pub fn percent(&self) -> u8 {
        let (done, total) = if self.total_bytes > 0 { (self.done_bytes, self.total_bytes) } else { (self.done_files, self.total_files) };
        if total == 0 {
            return if self.finished { 100 } else { 0 };
        }
        ((done.min(total) as u128 * 100 / total as u128) as u8).min(100)
    }
}

/// Операция над файлами в отдельном потоке.
pub struct FileJob {
    pub kind: JobKind,
    progress: Arc<Mutex<JobProgress>>,
    cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl FileJob {
    /// Начать операцию. Для `Delete` `dest` не нужен.
    pub fn start(kind: JobKind, sources: Vec<PathBuf>, dest: Option<PathBuf>, conflict: Conflict) -> FileJob {
        let progress = Arc::new(Mutex::new(JobProgress { counting: true, ..Default::default() }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (p, c) = (progress.clone(), cancel.clone());
        let handle = std::thread::spawn(move || {
            let mut w = Worker { p, cancel: c, conflict };
            w.run(kind, &sources, dest.as_deref());
        });
        FileJob { kind, progress, cancel, handle: Some(handle) }
    }

    /// Выполнить операцию сразу, в текущем потоке (для тестов и мелочей).
    pub fn run_blocking(kind: JobKind, sources: Vec<PathBuf>, dest: Option<PathBuf>, conflict: Conflict) -> JobProgress {
        let mut job = FileJob::start(kind, sources, dest, conflict);
        job.wait()
    }

    /// Снимок состояния.
    pub fn progress(&self) -> JobProgress {
        self.progress.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Попросить остановиться (после текущего блока данных).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn is_finished(&self) -> bool {
        self.progress.lock().map(|p| p.finished).unwrap_or(true)
    }

    /// Дождаться завершения.
    pub fn wait(&mut self) -> JobProgress {
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.progress()
    }
}

impl Drop for FileJob {
    fn drop(&mut self) {
        // Брошенная операция останавливается, а не работает «в никуда».
        if self.handle.is_some() && !self.is_finished() {
            self.cancel();
        }
    }
}

/// Куда попадёт источник `src` при копировании/переносе в `dest`.
pub fn target_path(src: &Path, dest: &Path) -> PathBuf {
    if dest.is_dir() {
        dest.join(src.file_name().unwrap_or_default())
    } else {
        dest.to_path_buf()
    }
}

/// Файлы назначения, которые уже существуют (для вопроса «заменить?»).
/// Проверяется верхний уровень: для каталога — сам каталог.
pub fn conflicts(sources: &[PathBuf], dest: &Path) -> Vec<PathBuf> {
    sources.iter().map(|s| target_path(s, dest)).filter(|t| t.symlink_metadata().is_ok()).collect()
}

/// Размер каталога (или файла): (байт, файлов). Ссылки не разыменовываются.
pub fn dir_size(path: &Path) -> (u64, u64) {
    let mut bytes = 0;
    let mut files = 0;
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        let md = match p.symlink_metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if md.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else {
            bytes += md.len();
            files += 1;
        }
    }
    (bytes, files)
}

/// Лежит ли `inner` внутри `outer` (или совпадает с ним).
///
/// Пути сравниваются в каноническом виде ([`canonical`]), причём `inner`
/// может ещё не существовать (это назначение копирования).
pub fn is_inside(inner: &Path, outer: &Path) -> bool {
    canonical(inner).starts_with(canonical(outer))
}

/// Канонический путь, даже если его конца ещё нет на диске: каноническим
/// делается ближайший существующий предок, а недостающие части
/// дописываются как есть.
///
/// Это важно в Windows: `canonicalize` возвращает путь вида `\\?\C:\...`,
/// и путь, который просто не удалось канонизировать (`C:\...`), не
/// совпадал бы с ним ни в одной части. Из-за этого копирование каталога
/// в его же подкаталог не распознавалось и шло бесконечно.
pub fn canonical(p: &Path) -> PathBuf {
    if let Ok(c) = p.canonicalize() {
        return c;
    }
    let mut rest = Vec::new();
    let mut cur = p;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            rest.push(name.to_os_string());
        }
        if let Ok(mut c) = parent.canonicalize() {
            for n in rest.iter().rev() {
                c.push(n);
            }
            return c;
        }
        cur = parent;
    }
    p.to_path_buf()
}

/// Исполнитель в потоке.
struct Worker {
    p: Arc<Mutex<JobProgress>>,
    cancel: Arc<AtomicBool>,
    conflict: Conflict,
}

/// Размер блока копирования: прогресс и отмена проверяются после каждого.
const BLOCK: usize = 1 << 20;

impl Worker {
    fn update(&self, f: impl FnOnce(&mut JobProgress)) {
        if let Ok(mut p) = self.p.lock() {
            f(&mut p);
        }
    }

    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn error(&self, path: &Path, e: impl std::fmt::Display) {
        let s = format!("{}: {}", path.display(), e);
        self.update(|p| p.errors.push(s));
    }

    fn run(&mut self, kind: JobKind, sources: &[PathBuf], dest: Option<&Path>) {
        // Подсчёт объёма.
        let (mut bytes, mut files) = (0, 0);
        for s in sources {
            let (b, f) = dir_size(s);
            bytes += b;
            files += f.max(1);
        }
        self.update(|p| {
            p.counting = false;
            p.total_bytes = if kind == JobKind::Delete { 0 } else { bytes };
            p.total_files = files;
        });
        for s in sources {
            if self.stopped() {
                break;
            }
            match kind {
                JobKind::Delete => self.delete(s),
                JobKind::Copy | JobKind::Move => {
                    let dest = match dest {
                        Some(d) => d,
                        None => {
                            self.error(s, "не задано назначение");
                            continue;
                        }
                    };
                    // Источник и назначение — один и тот же файл или каталог
                    // (например, `a.txt` → `A.txt` в Windows или macOS): только
                    // переименование, иначе «замена» удалила бы сам источник.
                    // Каталог `dir` → `DIR`: назначение «существует» и это
                    // каталог, но класть источник внутрь самого себя не нужно.
                    let target = if kind == JobKind::Move && same_file(s, dest) { dest.to_path_buf() } else { target_path(s, dest) };
                    if kind == JobKind::Move && same_file(s, &target) {
                        self.rename_same(s, &target);
                        continue;
                    }
                    if s.is_dir() && is_inside(&target, s) {
                        self.error(s, "нельзя копировать каталог в самого себя");
                        continue;
                    }
                    if kind == JobKind::Move {
                        self.move_one(s, &target);
                    } else {
                        self.copy_tree(s, &target);
                    }
                }
            }
        }
        let cancelled = self.stopped();
        self.update(|p| {
            p.finished = true;
            p.cancelled = cancelled;
            p.current.clear();
        });
    }

    /// Перенос «в себя»: `src` и `target` — один файл. Меняется только
    /// написание имени (регистр), если оно другое.
    fn rename_same(&mut self, src: &Path, target: &Path) {
        if src != target {
            if let Err(e) = fs::rename(src, target) {
                return self.error(src, e);
            }
        }
        let (b, f) = dir_size(target);
        self.update(|p| {
            p.done_bytes += b;
            p.done_files += f.max(1);
        });
    }

    /// Перенос: сначала быстрое переименование, если не вышло (другой
    /// диск) — копирование и удаление.
    ///
    /// Существующее назначение при замене не удаляется сразу, а
    /// отодвигается во временное имя рядом и удаляется только после
    /// успешного переноса. При ошибке или отмене оно возвращается на место.
    fn move_one(&mut self, src: &Path, target: &Path) {
        let mut aside = None;
        if target.symlink_metadata().is_ok() {
            if self.conflict == Conflict::Skip {
                let (_, f) = dir_size(src);
                self.update(|p| {
                    p.skipped += 1;
                    p.done_files += f;
                });
                return;
            }
            // Тот же каталог — тот же диск, поэтому `rename` здесь надёжен.
            let tmp = temp_sibling(target);
            if let Err(e) = fs::rename(target, &tmp) {
                return self.error(target, e);
            }
            aside = Some(tmp);
        }
        let ok = if fs::rename(src, target).is_ok() {
            let (b, f) = dir_size(target);
            self.update(|p| {
                p.done_bytes += b;
                p.done_files += f.max(1);
            });
            true
        } else {
            let errors_before = self.progress_errors();
            self.copy_tree(src, target);
            let copied = !self.stopped() && self.progress_errors() == errors_before;
            if copied {
                if let Err(e) = remove_any(src) {
                    self.error(src, e);
                }
            } else {
                // Недоделанная копия: назначения до переноса не было
                // (или оно отодвинуто), так что удаляем только своё.
                let _ = remove_any(target);
            }
            copied
        };
        if let Some(tmp) = aside {
            if ok {
                if let Err(e) = remove_any(&tmp) {
                    self.error(&tmp, e);
                }
            } else if let Err(e) = fs::rename(&tmp, target) {
                self.error(target, format!("не удалось вернуть прежний файл, он сохранён как {}: {}", tmp.display(), e));
            }
        }
    }

    fn progress_errors(&self) -> usize {
        self.p.lock().map(|p| p.errors.len()).unwrap_or(0)
    }

    fn copy_tree(&mut self, src: &Path, target: &Path) {
        if self.stopped() {
            return;
        }
        let md = match src.symlink_metadata() {
            Ok(m) => m,
            Err(e) => return self.error(src, e),
        };
        if md.file_type().is_symlink() {
            self.copy_link(src, target);
        } else if md.is_dir() {
            if let Err(e) = fs::create_dir_all(target) {
                return self.error(target, e);
            }
            let entries = match fs::read_dir(src) {
                Ok(rd) => rd,
                Err(e) => return self.error(src, e),
            };
            for e in entries.flatten() {
                if self.stopped() {
                    return;
                }
                self.copy_tree(&e.path(), &target.join(e.file_name()));
            }
            let _ = fs::set_permissions(target, md.permissions());
        } else {
            self.copy_file(src, target, &md);
        }
    }

    fn copy_link(&mut self, src: &Path, target: &Path) {
        #[cfg(unix)]
        {
            if target.symlink_metadata().is_ok() {
                if self.conflict == Conflict::Skip {
                    self.update(|p| {
                        p.skipped += 1;
                        p.done_files += 1;
                    });
                    return;
                }
                let _ = remove_any(target);
            }
            match fs::read_link(src).and_then(|to| std::os::unix::fs::symlink(to, target)) {
                Ok(()) => self.update(|p| p.done_files += 1),
                Err(e) => self.error(src, e),
            }
        }
        #[cfg(not(unix))]
        {
            // На Windows копируется то, на что указывает ссылка.
            match src.metadata() {
                Ok(md) if md.is_dir() => self.copy_tree_follow(src, target),
                Ok(md) => self.copy_file(src, target, &md),
                Err(e) => self.error(src, e),
            }
        }
    }

    #[cfg(not(unix))]
    fn copy_tree_follow(&mut self, src: &Path, target: &Path) {
        if let Err(e) = fs::create_dir_all(target) {
            return self.error(target, e);
        }
        if let Ok(rd) = fs::read_dir(src) {
            for e in rd.flatten() {
                self.copy_tree(&e.path(), &target.join(e.file_name()));
            }
        }
    }

    fn copy_file(&mut self, src: &Path, target: &Path, md: &fs::Metadata) {
        let name = src.display().to_string();
        self.update(|p| p.current = name);
        if target.symlink_metadata().is_ok() {
            if self.conflict == Conflict::Skip {
                let len = md.len();
                self.update(|p| {
                    p.skipped += 1;
                    p.done_files += 1;
                    p.done_bytes += len;
                });
                return;
            }
            if same_file(src, target) {
                return self.error(src, "файл нельзя скопировать сам в себя");
            }
        }
        match self.copy_data(src, target) {
            Ok(()) => {
                let _ = fs::set_permissions(target, md.permissions());
                if let (Ok(t), Ok(f)) = (md.modified(), fs::OpenOptions::new().write(true).open(target)) {
                    let _ = f.set_modified(t);
                }
                self.update(|p| p.done_files += 1);
            }
            Err(e) => {
                // Данные пишутся во временный файл (его `copy_data` уже
                // удалил), так что прежний файл назначения не тронут.
                if !self.stopped() {
                    self.error(src, e);
                }
            }
        }
    }

    fn copy_data(&mut self, src: &Path, target: &Path) -> io::Result<()> {
        // Пишем во временный файл рядом и подменяем назначение только
        // целиком записанной копией: при ошибке или отмене прежний файл
        // назначения (если он был) остаётся как есть.
        let tmp = temp_sibling(target);
        let res = self.copy_data_to(src, &tmp).and_then(|()| fs::rename(&tmp, target));
        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res
    }

    fn copy_data_to(&mut self, src: &Path, tmp: &Path) -> io::Result<()> {
        let mut r = fs::File::open(src)?;
        let mut w = fs::OpenOptions::new().write(true).create_new(true).open(tmp)?;
        let mut buf = vec![0u8; BLOCK];
        loop {
            if self.stopped() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "остановлено"));
            }
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n])?;
            self.update(|p| p.done_bytes += n as u64);
        }
        w.flush()
    }

    fn delete(&mut self, path: &Path) {
        if self.stopped() {
            return;
        }
        let md = match path.symlink_metadata() {
            Ok(m) => m,
            Err(e) => return self.error(path, e),
        };
        let name = path.display().to_string();
        self.update(|p| p.current = name);
        if md.is_dir() {
            if let Ok(rd) = fs::read_dir(path) {
                for e in rd.flatten() {
                    self.delete(&e.path());
                }
            }
            if self.stopped() {
                return;
            }
            if let Err(e) = fs::remove_dir(path) {
                self.error(path, e);
            }
        } else {
            match fs::remove_file(path) {
                Ok(()) => self.update(|p| p.done_files += 1),
                Err(e) => self.error(path, e),
            }
        }
    }
}

/// Один ли это файл (по каноническому пути). Учитывает файловые системы
/// без различия регистра: в Windows `a.txt` и `A.txt` — один файл.
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Свободное временное имя рядом с `path` (в том же каталоге — значит,
/// на том же диске, и `rename` на него и с него не копирует данные).
pub(crate) fn temp_sibling(path: &Path) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    loop {
        let n = N.fetch_add(1, Ordering::Relaxed);
        let p = parent.join(format!(".{}.{}-{}.tvtmp", name, std::process::id(), n));
        if p.symlink_metadata().is_err() {
            return p;
        }
    }
}

/// Записать файл целиком или не трогать вовсе.
///
/// Данные пишутся во временный файл рядом, сбрасываются на диск
/// (`sync_all`) и только потом заменяют `path` через `rename`. Если запись
/// оборвётся (ошибка, нет места, сбой питания), прежнее содержимое `path`
/// останется целым — в отличие от `fs::write`, которая сначала обнуляет
/// файл. Если `path` — символическая ссылка, заменяется файл, на который
/// она указывает, а сама ссылка остаётся.
pub fn write_atomic(path: &Path, data: impl AsRef<[u8]>) -> io::Result<()> {
    let real = match path.symlink_metadata() {
        Ok(md) if md.file_type().is_symlink() => path.canonicalize()?,
        _ => path.to_path_buf(),
    };
    let tmp = temp_sibling(&real);
    let res = (|| {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(data.as_ref())?;
        f.sync_all()?;
        drop(f);
        // Права прежнего файла (в Windows атрибут «только чтение» не
        // переносим: такой временный файл потом нельзя было бы удалить).
        #[cfg(unix)]
        if let Ok(md) = fs::metadata(&real) {
            let _ = fs::set_permissions(&tmp, md.permissions());
        }
        fs::rename(&tmp, &real)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Удалить файл, ссылку или каталог целиком.
pub fn remove_any(path: &Path) -> io::Result<()> {
    let md = path.symlink_metadata()?;
    if md.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tv-fileops-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn tree(root: &Path) {
        fs::create_dir_all(root.join("src/sub")).unwrap();
        fs::write(root.join("src/a.txt"), "привет").unwrap();
        fs::write(root.join("src/sub/b.bin"), vec![7u8; 3 * BLOCK + 5]).unwrap();
    }

    #[test]
    fn copy_dir_into_dir() {
        let d = tmp("copy");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let p = FileJob::run_blocking(JobKind::Copy, vec![d.join("src")], Some(d.join("dst")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(fs::read_to_string(d.join("dst/src/a.txt")).unwrap(), "привет");
        assert_eq!(fs::metadata(d.join("dst/src/sub/b.bin")).unwrap().len(), (3 * BLOCK + 5) as u64);
        assert_eq!((p.done_files, p.total_files), (2, 2));
        assert_eq!(p.percent(), 100);
        // Повтор со «пропустить» ничего не меняет.
        let p = FileJob::run_blocking(JobKind::Copy, vec![d.join("src/a.txt")], Some(d.join("dst/src")), Conflict::Skip);
        assert_eq!(p.skipped, 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_with_new_name_and_conflicts() {
        let d = tmp("rename");
        tree(&d);
        let p = FileJob::run_blocking(JobKind::Copy, vec![d.join("src/a.txt")], Some(d.join("c.txt")), Conflict::Overwrite);
        assert!(p.errors.is_empty());
        assert!(d.join("c.txt").exists());
        assert_eq!(conflicts(&[d.join("src/a.txt")], &d.join("c.txt")), vec![d.join("c.txt")]);
        assert!(conflicts(&[d.join("src/a.txt")], &d.join("nope.txt")).is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn no_copy_into_itself() {
        let d = tmp("self");
        tree(&d);
        let p = FileJob::run_blocking(JobKind::Copy, vec![d.join("src")], Some(d.join("src/sub")), Conflict::Overwrite);
        assert_eq!(p.errors.len(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_and_delete() {
        let d = tmp("move");
        tree(&d);
        fs::create_dir(d.join("dst")).unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("src")], Some(d.join("dst")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert!(!d.join("src").exists());
        assert!(d.join("dst/src/sub/b.bin").exists());
        let p = FileJob::run_blocking(JobKind::Delete, vec![d.join("dst")], None, Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert!(!d.join("dst").exists());
        assert_eq!(p.done_files, 2);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn cancel_stops_and_cleans() {
        let d = tmp("cancel");
        fs::write(d.join("big"), vec![1u8; 64 * BLOCK]).unwrap();
        let mut job = FileJob::start(JobKind::Copy, vec![d.join("big")], Some(d.join("copy")), Conflict::Overwrite);
        job.cancel();
        let p = job.wait();
        assert!(p.finished && p.cancelled);
        assert!(!d.join("copy").exists() || fs::metadata(d.join("copy")).unwrap().len() < 64 * BLOCK as u64);
        let _ = fs::remove_dir_all(&d);
    }

    /// Файлы каталога, кроме служебных временных (`.tvtmp`): их быть не должно.
    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn move_case_only_rename_keeps_file() {
        // В Windows и macOS `a.txt` и `A.txt` — один файл: раньше «замена»
        // удаляла сам источник.
        let d = tmp("case");
        fs::write(d.join("a.txt"), "данные").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("a.txt")], Some(d.join("A.txt")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(names(&d), vec!["A.txt".to_string()]);
        assert_eq!(fs::read_to_string(d.join("A.txt")).unwrap(), "данные");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_onto_itself_keeps_file() {
        let d = tmp("onto");
        fs::write(d.join("a.txt"), "данные").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("a.txt")], Some(d.clone()), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(names(&d), vec!["a.txt".to_string()]);
        assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "данные");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_dir_case_only_rename() {
        let d = tmp("casedir");
        fs::create_dir(d.join("dir")).unwrap();
        fs::write(d.join("dir/f"), "x").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("dir")], Some(d.join("DIR")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(names(&d), vec!["DIR".to_string()]);
        assert_eq!(fs::read_to_string(d.join("DIR/f")).unwrap(), "x");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_move_restores_target() {
        // Источника нет — перенос не удался. Раньше назначение к этому
        // моменту было уже удалено.
        let d = tmp("restore");
        fs::write(d.join("t.txt"), "прежнее").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("missing")], Some(d.join("t.txt")), Conflict::Overwrite);
        assert!(!p.errors.is_empty());
        assert_eq!(names(&d), vec!["t.txt".to_string()]);
        assert_eq!(fs::read_to_string(d.join("t.txt")).unwrap(), "прежнее");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn move_into_dir_replaces_file() {
        let d = tmp("replace");
        fs::write(d.join("a"), "новое").unwrap();
        fs::create_dir(d.join("t")).unwrap();
        fs::write(d.join("t/old"), "старое").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("a")], Some(d.join("t")), Conflict::Overwrite);
        // `t` — каталог, поэтому `a` кладётся внутрь, а не вместо него.
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(names(&d), vec!["t".to_string()]);
        assert_eq!(names(&d.join("t")), vec!["a".to_string(), "old".to_string()]);
        // Замена существующего файла внутри каталога.
        fs::write(d.join("b"), "свежее").unwrap();
        fs::write(d.join("t/b"), "устаревшее").unwrap();
        let p = FileJob::run_blocking(JobKind::Move, vec![d.join("b")], Some(d.join("t")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(fs::read_to_string(d.join("t/b")).unwrap(), "свежее");
        assert_eq!(names(&d.join("t")), vec!["a".to_string(), "b".to_string(), "old".to_string()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_overwrite_and_cancel_keep_old_target() {
        let d = tmp("copyover");
        fs::write(d.join("big"), vec![1u8; 64 * BLOCK]).unwrap();
        fs::write(d.join("copy"), "прежнее").unwrap();
        // Отмена до конца копирования: прежний файл назначения цел.
        let mut job = FileJob::start(JobKind::Copy, vec![d.join("big")], Some(d.join("copy")), Conflict::Overwrite);
        job.cancel();
        let p = job.wait();
        assert!(p.cancelled);
        assert_eq!(fs::read_to_string(d.join("copy")).unwrap(), "прежнее");
        assert_eq!(names(&d), vec!["big".to_string(), "copy".to_string()]);
        // Обычная замена.
        let p = FileJob::run_blocking(JobKind::Copy, vec![d.join("big")], Some(d.join("copy")), Conflict::Overwrite);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(fs::metadata(d.join("copy")).unwrap().len(), 64 * BLOCK as u64);
        assert_eq!(names(&d), vec!["big".to_string(), "copy".to_string()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn write_atomic_replaces_or_keeps() {
        let d = tmp("atomic");
        let f = d.join("f.txt");
        write_atomic(&f, "один").unwrap();
        write_atomic(&f, "два").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "два");
        // Записать не удалось (на месте файла — каталог): ничего не испорчено,
        // временный файл убран.
        fs::create_dir(d.join("dir")).unwrap();
        fs::write(d.join("dir/x"), "x").unwrap();
        assert!(write_atomic(&d.join("dir"), "данные").is_err());
        assert_eq!(fs::read_to_string(d.join("dir/x")).unwrap(), "x");
        assert_eq!(names(&d), vec!["dir".to_string(), "f.txt".to_string()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sizes() {
        let d = tmp("size");
        tree(&d);
        assert_eq!(dir_size(&d.join("src")), ((3 * BLOCK + 5 + "привет".len()) as u64, 2));
        assert!(is_inside(&d.join("src/sub"), &d.join("src")));
        assert!(!is_inside(&d.join("src"), &d.join("src/sub")));
        // Назначение ещё не существует — всё равно распознаётся.
        assert!(is_inside(&d.join("src/sub/src"), &d.join("src")));
        assert!(!is_inside(&d.join("dst/src"), &d.join("src")));
        let _ = fs::remove_dir_all(&d);
    }
}
