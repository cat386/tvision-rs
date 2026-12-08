//! Записи каталога: шаблоны имён, чтение и сортировка каталога, дата файла.

use super::*;

/// Сопоставление имени с шаблоном (`*` — любые символы, `?` — один символ).
/// На Windows регистр не учитывается.
pub fn wild_match(pattern: &str, name: &str) -> bool {
    // «*.*» в DOS означало «все файлы», в том числе без расширения.
    if pattern == "*" || pattern == "*.*" {
        return true;
    }
    let norm = |c: char| if cfg!(windows) { to_upper(c) } else { c };
    let p: Vec<char> = pattern.chars().map(norm).collect();
    let n: Vec<char> = name.chars().map(norm).collect();
    // Классический алгоритм с возвратом к последней звёздочке.
    let (mut i, mut j) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while j < n.len() {
        if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

/// Есть ли в имени символы шаблона (`isWild`).
pub fn is_wild(s: &str) -> bool {
    s.contains('*') || s.contains('?')
}

/// Запись о файле (`TSearchRec`).
#[derive(Clone, Debug, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

impl FileEntry {
    /// Текст в списке: каталоги — с разделителем на конце (`getText`).
    pub fn display(&self) -> String {
        if self.is_dir {
            format!("{}{}", self.name, MAIN_SEPARATOR)
        } else {
            self.name.clone()
        }
    }
}

/// Порядок файлов (`TFileCollection::compare`): сначала файлы, потом каталоги,
/// `..` — в самом конце.
pub(super) fn compare_entries(a: &FileEntry, b: &FileEntry) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    if a.name == b.name {
        return Equal;
    }
    if a.name == ".." {
        return Greater;
    }
    if b.name == ".." {
        return Less;
    }
    match (a.is_dir, b.is_dir) {
        (true, false) => Greater,
        (false, true) => Less,
        _ => a.name.cmp(&b.name),
    }
}

/// Читает каталог: файлы по шаблону, все подкаталоги и `..` (`readDirectory`).
pub fn read_directory(dir: &Path, wildcard: &str) -> Vec<FileEntry> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let meta = e.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            if is_dir {
                if name.starts_with('.') {
                    continue;
                }
            } else if !wild_match(wildcard, &name) {
                continue;
            }
            v.push(FileEntry { name, is_dir, size: meta.as_ref().map(|m| m.len()).unwrap_or(0), modified: meta.and_then(|m| m.modified().ok()) });
        }
    }
    if dir.parent().is_some() {
        let modified = std::fs::metadata(dir.join("..")).and_then(|m| m.modified()).ok();
        v.push(FileEntry { name: "..".into(), is_dir: true, size: 0, modified });
    }
    v.sort_by(compare_entries);
    v
}

/// Перевод времени в местные дату и время: (год, месяц 1..12, день, час, минута).
pub fn civil_time(t: SystemTime) -> (i64, u32, u32, u32, u32) {
    let d = crate::platform::time::local(t);
    (d.year, d.month, d.day, d.hour, d.minute)
}
