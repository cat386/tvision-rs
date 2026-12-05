//! Тесты файловой панели.

use super::entry::{class_by_name, FileClass};
use super::filter::{glob_match, FileFilter};
use super::format::{format_size_full, format_size_short};

#[test]
fn globs() {
    assert!(glob_match("*.rs", "main.rs", true));
    assert!(!glob_match("*.rs", "main.rsx", true));
    assert!(glob_match("ma?n.*", "main.c", true));
    assert!(glob_match("[a-c]*", "beta", true));
    assert!(!glob_match("[!a-c]*", "beta", true));
    assert!(glob_match("*shot*", "screenshot.png", true));
    assert!(glob_match("*.PNG", "a.png", false));
    assert!(!glob_match("*.PNG", "a.png", true));
    assert!(glob_match("*", "", true));
    assert!(glob_match("a*b*c", "aXXbYYc", true));
    assert!(!glob_match("a*b*c", "aXXbYY", true));
    assert!(glob_match("отчёт*", "отчёт-2026.txt", true));
}

#[test]
fn filters() {
    let f = FileFilter::parse("*.jpg,!*shot*");
    assert!(f.hides("a.jpg"));
    assert!(!f.hides("screenshot.jpg"));
    assert!(!f.hides("a.png"));
    let f = FileFilter::parse("*,!*.rs");
    assert!(f.hides("a.txt") && !f.hides("main.rs"));
    assert!(FileFilter::parse(" ").is_empty());
}

#[test]
fn sizes_and_classes() {
    assert_eq!(format_size_short(1234567), "1234567");
    assert_eq!(format_size_short(12 * 1024 * 1024), "12.0M");
    assert_eq!(format_size_short(3 * 1024 * 1024 * 1024), "3.00G");
    assert_eq!(format_size_full(1234567), "1 234 567");
    assert_eq!(format_size_full(12), "12");
    assert_eq!(class_by_name("x.tar.gz"), FileClass::Archive);
    assert_eq!(class_by_name("Photo.JPG"), FileClass::Image);
    assert_eq!(class_by_name("main.rs"), FileClass::Source);
    assert_eq!(class_by_name("notes~"), FileClass::Temp);
    assert_eq!(class_by_name(".bashrc"), FileClass::Normal);
}
