//! Снимки экрана для руководства: `docs/guide/shots/*.svg`.
//!
//! Запуск (его же делает сборка PDF `tools/guide-pdf/build.py`):
//! ```text
//! cargo run --example guide_shots
//! ```
//!
//! Снимки делают **настоящие** программы-примеры, без единой правки в их
//! коде: каждая запускается с переменной окружения `TVISION_SCRIPT` —
//! тогда `Program::with_terminal` берёт вместо терминала
//! [`ScriptBackend`](tvision::platform::ScriptBackend). Он «нажимает»
//! клавиши сценария, а по слову `shot:имя` сохраняет экран в SVG
//! (`ScreenBuffer::to_svg`), в цвете и с векторными рамками.
//!
//! Чтобы снимки не зависели от машины, программы работают с 256 цветами,
//! по-русски, из своей копии в `target/guide-shots` (настройки «рядом с
//! программой» — свежие) и со своими `APPDATA`/`HOME`.
//!
//! Добавить снимок: допишите `shot:имя` в сценарий (или новый запуск в
//! [`RUNS`]), запустите пример и вставьте картинку в главу:
//! `![Подпись](shots/имя.svg)` и строку `*Рис. N. Подпись.*` под ней.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Один запуск программы: пример (`example`) или инструмент из `tools/`.
struct Run {
    bin: &'static str,
    tool: bool,
    args: &'static [&'static str],
    script: &'static str,
}

const fn ex(bin: &'static str, script: &'static str) -> Run {
    Run { bin, tool: false, args: &[], script }
}

const RUNS: &[Run] = &[
    // ---- Уроки ----
    ex("learn_01_hello", "shot:l01_hello"),
    ex("learn_02_menu", "F10 Down shot:l02_menu Esc Esc F2 shot:l02_message"),
    ex("learn_03_windows", "F3 F3 F3 shot:l03_windows"),
    ex("learn_04_coords", "shot:l04_coords F2 shot:l04_dialog"),
    ex("learn_05_dialog", r#"F2 "Анна" shot:l05_dialog"#),
    ex("learn_06_form", "F2 shot:l06_form"),
    ex("learn_07_view", "Space Space Space Tab Space shot:l07_view"),
    ex("learn_08_todo", r#"Ins "Купить хлеб" Enter Ins "Позвонить маме" Enter Ins "Сдать отчёт" Enter Up Up F4 shot:l08_todo"#),
    ex("guide_contacts", "shot:l09_contacts F4 shot:l09_edit"),
    ex("mvc_contacts", "shot:l11_mvc Enter shot:l11_record"),
    ex("sqlite_query", r#""SELECT name, population FROM cities ORDER BY 2 DESC" Enter Home shot:l12_sql"#),
    ex("layout_demo", "F2 shot:l13_login Esc F3 shot:l13_calc"),
    Run { bin: "tvcreator", tool: true, args: &["tools/tvcreator/forms/login.tvui"], script: "size:100x30 shot:l14_tvcreator" },
    ex("themes", "F3 shot:l15_themes"),
    Run { bin: "tvtheme", tool: true, args: &[], script: "size:100x30 shot:l15_tvtheme" },
    ex("app_settings", "F9 shot:l16_settings"),
    // ---- Справочник ----
    ex(
        "gallery",
        "shot:r_toast wait:4500 shot:r_input@2,5,76,9 shot:r_slider@2,12,52,1 \
         Ctrl+PgDn wait:1500 shot:r_charts@2,5,60,13 \
         Ctrl+PgDn shot:r_crumbs@2,5,74,2 \
         Ctrl+PgDn shot:r_hex@2,5,76,5 shot:r_diff@2,11,76,7",
    ),
    ex("tabs", "shot:r_tabs@7,3,68,18"),
    ex("command_palette", r#"Ctrl+P "сох" shot:r_palette@8,1,66,6"#),
    ex("progress", "F4 shot:r_progress"),
    ex("three_panes", "shot:r_panes"),
    ex("table", "F3 shot:r_table"),
    ex("treeview", "shot:r_tree"),
    Run { bin: "markdown", tool: false, args: &["docs/guide/01-first-program.md"], script: "shot:r_markdown" },
    Run { bin: "tvedit", tool: false, args: &["examples/learn_02_menu.rs"], script: "shot:r_editor F3 shot:r_filedlg" },
    ex("colors", "F2 shot:r_colors"),
    ex("lfm", "shot:r_lfm"),
    ex("json_parse", "F9 shot:r_json"),
    ex("sql_contacts", "shot:r_sql_contacts"),
    ex("sql_console", "shot:r_sql_console"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn cargo(args: &[&str]) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = Command::new(cargo).args(args).current_dir(root()).status().map(|s| s.success()).unwrap_or(false);
    assert!(ok, "не собралось: cargo {}", args.join(" "));
}

/// Запустить программу по сценарию; `false` — не уложилась во время.
fn run(r: &Run, bin: &Path, shots: &Path, home: &Path) -> bool {
    let mut cmd = Command::new(bin);
    cmd.args(r.args)
        .current_dir(root())
        .env("TVISION_SCRIPT", r.script)
        .env("TVISION_SHOTS", shots)
        .env("TVISION_COLORS", "256")
        .env("LANG", "ru_RU.UTF-8")
        .env("LC_ALL", "ru_RU.UTF-8")
        .env("APPDATA", home)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env_remove("TVISION_THEME")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    let mut child = cmd.spawn().unwrap_or_else(|e| panic!("{}: {e}", bin.display()));
    let t0 = Instant::now();
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return true;
        }
        if t0.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main() {
    let root = root();
    let shots = root.join("docs/guide/shots");
    let work = root.join("target/guide-shots");

    // 1. Собрать программы (себя не пересобираем: файл занят).
    let mut args = vec!["build", "--features", "sqlite"];
    for r in RUNS.iter().filter(|r| !r.tool) {
        if !args.contains(&r.bin) {
            args.extend(["--example", r.bin]);
        }
    }
    cargo(&args);
    cargo(&["build", "-p", "tvcreator", "-p", "tvtheme"]);

    // 2. Старые снимки — убрать: остаются только те, что есть в сценариях.
    let _ = std::fs::create_dir_all(&shots);
    for e in std::fs::read_dir(&shots).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "svg") {
            let _ = std::fs::remove_file(e.path());
        }
    }

    // 3. Снять.
    let mut failed = Vec::new();
    for r in RUNS {
        let from = root.join("target/debug").join(if r.tool { "" } else { "examples" }).join(exe(r.bin));
        let dir = work.join(r.bin);
        let home = work.join("home");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::create_dir_all(&home)).expect("каталог target/guide-shots");
        let bin = dir.join(exe(r.bin));
        std::fs::copy(&from, &bin).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
        let ok = run(r, &bin, &shots, &home);
        for name in r.script.split_whitespace().filter_map(|w| w.strip_prefix("shot:")) {
            let name = name.split('@').next().unwrap_or(name);
            let file = shots.join(format!("{name}.svg"));
            if ok && file.exists() {
                println!("{}", file.strip_prefix(&root).unwrap_or(&file).display());
            } else {
                failed.push(format!("{name} ({})", r.bin));
            }
        }
    }
    if !failed.is_empty() {
        eprintln!("не сняты: {}", failed.join(", "));
        std::process::exit(1);
    }
}
