//! Форматирование размеров и дат, список корней (дисков).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Размер в 7 символов: `1234567`, `12.3M`, `1.20G`…
pub fn format_size_short(n: u64) -> String {
    if n < 10_000_000 {
        return n.to_string();
    }
    let units = ['K', 'M', 'G', 'T', 'P'];
    let mut v = n as f64 / 1024.0;
    let mut u = 0;
    while v >= 1000.0 && u + 1 < units.len() {
        v /= 1024.0;
        u += 1;
    }
    if v < 10.0 {
        format!("{:.2}{}", v, units[u])
    } else if v < 100.0 {
        format!("{:.1}{}", v, units[u])
    } else {
        format!("{:.0}{}", v, units[u])
    }
}

/// Размер с разделением разрядов: `1 234 567`.
pub fn format_size_full(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Дата `дд.мм.гг чч:мм` (14 символов).
pub fn format_time_short(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let d = crate::platform::time::local(t);
            format!("{:02}.{:02}.{:02} {:02}:{:02}", d.day, d.month, d.year.rem_euclid(100), d.hour, d.minute)
        }
        None => String::new(),
    }
}

/// Дата `дд.мм.гггг чч:мм:сс`.
pub fn format_time_full(t: Option<SystemTime>) -> String {
    match t {
        Some(t) => {
            let d = crate::platform::time::local(t);
            format!("{:02}.{:02}.{:04} {:02}:{:02}:{:02}", d.day, d.month, d.year, d.hour, d.minute, d.second)
        }
        None => String::new(),
    }
}

/// Корни для выбора диска/точки монтирования: на Windows — диски `A:\`…`Z:\`,
/// на Unix — `/`, домашний каталог, `/mnt/*`, `/media/*`, `/media/$USER/*`.
pub fn available_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        for c in b'A'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", c as char));
            if p.exists() {
                v.push(p);
            }
        }
    } else {
        v.push(PathBuf::from("/"));
        if let Some(h) = std::env::var_os("HOME") {
            v.push(PathBuf::from(h));
        }
        let user = std::env::var("USER").unwrap_or_default();
        for base in ["/mnt".to_string(), "/media".to_string(), format!("/media/{}", user), "/Volumes".to_string()] {
            if let Ok(rd) = fs::read_dir(&base) {
                let mut items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
                items.sort();
                for p in items {
                    if !v.contains(&p) && p != Path::new("/media").join(&user) {
                        v.push(p);
                    }
                }
            }
        }
    }
    v
}
