//! Страховочные снимки экрана: виджеты рисуются на «невидимом» терминале
//! после набора клавиш, а результат (текст и цвет каждой ячейки)
//! сравнивается с эталоном в `tests/snapshots/<имя>.txt`.
//!
//! Снимки нужны, чтобы перестройка кода (рефакторинг) не меняла вид на
//! экране. Если вид изменился намеренно, эталоны пересоздаются так:
//!
//! ```text
//! UPDATE_SNAPSHOTS=1 cargo test --test snapshots
//! ```
//!
//! Формат эталона: для каждой строки экрана — сама строка в `|…|` и под ней
//! цвета в виде «серий»: `1F×10 70×5` (атрибут в шестнадцатеричном виде и
//! сколько ячеек подряд им окрашено).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tvision::platform::{HeadlessBackend, RawEvent};
use tvision::*;

// ----------------------------------------------------------------------
// Клавиши и мышь
// ----------------------------------------------------------------------

fn key(k: Key) -> RawEvent {
    RawEvent::Key(KeyEvent::new(k, Mods::NONE))
}

fn ckey(k: Key) -> RawEvent {
    RawEvent::Key(KeyEvent::new(k, Mods::CTRL))
}

fn ch(c: char) -> RawEvent {
    RawEvent::Key(KeyEvent::new(Key::Char(c), Mods::NONE))
}

/// Несколько нажатий одной клавиши.
fn times(n: usize, k: Key) -> Vec<RawEvent> {
    (0..n).map(|_| key(k)).collect()
}

/// Набор строки по буквам.
fn typed(s: &str) -> Vec<RawEvent> {
    s.chars().map(ch).collect()
}

// ----------------------------------------------------------------------
// Снимок и сравнение с эталоном
// ----------------------------------------------------------------------

const W: usize = 60;
const H: usize = 16;

/// Запускает программу без меню и строки состояния, вставляет окно,
/// подаёт события и перерисовывает экран.
fn run(win: Window, input: Vec<RawEvent>) -> Program {
    let mut b = HeadlessBackend::new(W as i32, H as i32);
    b.input.extend(input);
    let mut app = Program::new(Box::new(b), None, None);
    let wid = app.insert_window(win);
    assert!(wid != 0, "окно не вставилось");
    app.pump(&mut program::NoHandler);
    app.redraw();
    app
}

/// Текст и цвета экрана в виде эталона. `mask` правит строки текста
/// (например, прячет путь к временному каталогу и дату).
fn render(app: &Program, mask: &dyn Fn(String) -> String) -> String {
    let scr = app.screen();
    let mut out = String::new();
    for y in 0..H {
        let text = mask(scr.line_text(y));
        out.push('|');
        out.push_str(&text);
        out.push_str("|\n");
        if text.contains("<путь>") {
            // Длина пути разная на разных машинах — цвета строки тоже.
            out.push_str("(цвета не сравниваются)\n");
            continue;
        }
        let mut runs: Vec<(color::Attr, usize)> = Vec::new();
        for x in 0..W {
            let a = scr.get(x, y).attr;
            match runs.last_mut() {
                Some((pa, n)) if *pa == a => *n += 1,
                _ => runs.push((a, 1)),
            }
        }
        let line: Vec<String> = runs.iter().map(|(a, n)| format!("{:02X}×{}", a, n)).collect();
        out.push_str(&line.join(" "));
        out.push('\n');
    }
    out
}

/// Сравнивает снимок с эталоном; при `UPDATE_SNAPSHOTS=1` записывает эталон.
fn check(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots").join(format!("{}.txt", name));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    // Эталон мог попасть в рабочую копию с переводами строк Windows.
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("нет эталона {}: запустите с UPDATE_SNAPSHOTS=1", path.display()))
        .replace("\r\n", "\n");
    if expected != actual {
        let diff: Vec<String> = expected
            .lines()
            .zip(actual.lines())
            .enumerate()
            .filter(|(_, (e, a))| e != a)
            .take(6)
            .map(|(i, (e, a))| format!("строка {}:\n  было:  {}\n  стало: {}", i + 1, e, a))
            .collect();
        panic!("снимок «{}» отличается от эталона:\n{}\n\nэкран целиком:\n{}", name, diff.join("\n"), actual);
    }
}

fn snap(name: &str, win: Window, input: Vec<RawEvent>) -> Program {
    let app = run(win, input);
    check(name, &render(&app, &|s| s));
    app
}

/// Окно во весь экран с вертикальной (и, если нужно, горизонтальной)
/// полосой прокрутки.
fn window(title: &str, hbar: bool) -> (Window, ViewId, Option<ViewId>) {
    let mut w = Window::new(Rect::new(0, 0, W as i32, H as i32), title, 1);
    let v = w.standard_scroll_bar(true);
    let h = if hbar { Some(w.standard_scroll_bar(false)) } else { None };
    (w, v, h)
}

// ----------------------------------------------------------------------
// ListBox
// ----------------------------------------------------------------------

fn listbox_window(cols: usize) -> Window {
    let (mut w, v, _) = window("Список", false);
    let mut lb = ListBox::new(w.interior(), cols, Some(v));
    lb.set_items((1..=40).map(|i| format!("Пункт номер {}", i)).collect());
    w.add(lb);
    w
}

#[test]
fn listbox_start() {
    snap("listbox_start", listbox_window(1), vec![]);
}

#[test]
fn listbox_keys() {
    let mut input = times(3, Key::Down);
    input.extend([key(Key::PgDn), key(Key::End), key(Key::Up)]);
    snap("listbox_keys", listbox_window(1), input);
}

#[test]
fn listbox_last() {
    snap("listbox_last", listbox_window(1), vec![ckey(Key::PgDn), key(Key::Up), key(Key::Home)]);
}

#[test]
fn listbox_columns() {
    snap("listbox_columns", listbox_window(2), vec![key(Key::Right), key(Key::Down), key(Key::PgDn), key(Key::Left)]);
}

// ----------------------------------------------------------------------
// Table
// ----------------------------------------------------------------------

fn table_window(setup: impl FnOnce(Table) -> Table) -> Window {
    let (mut w, v, h) = window("Таблица", true);
    let rows = (1..=30)
        .map(|i| {
            vec![
                format!("Строка {}", i),
                ["Тверь", "Москва", "Казань"][i % 3].to_string(),
                (i * 7 % 100).to_string(),
                format!("Заметка, довольно длинная, номер {}", i),
            ]
        })
        .collect();
    let model = VecTableModel::new(&["Имя", "Город", "Число", "Заметка"], rows).editable(true);
    let t = setup(Table::new(w.interior(), Box::new(model), Some(v), h));
    w.add(t);
    w
}

#[test]
fn table_start() {
    snap("table_start", table_window(|t| t.row_numbers(true)), vec![]);
}

#[test]
fn table_keys() {
    let mut input = times(4, Key::Down);
    input.extend([key(Key::Right), key(Key::Right), key(Key::PgDn), key(Key::Right), key(Key::Right)]);
    snap("table_keys", table_window(|t| t.row_numbers(true)), input);
}

#[test]
fn table_end() {
    snap("table_end", table_window(|t| t), vec![ckey(Key::End), key(Key::Up), key(Key::Home)]);
}

#[test]
fn table_edit() {
    let mut input = vec![key(Key::Down), key(Key::F(2))];
    input.extend(typed("ов"));
    snap("table_edit", table_window(|t| t), input);
}

// ----------------------------------------------------------------------
// TreeView
// ----------------------------------------------------------------------

fn tree_window() -> Window {
    let (mut w, v, h) = window("Дерево", true);
    let roots = vec![
        TreeNode::new("Документы")
            .child(TreeNode::new("Отчёты").children((1..=6).map(|i| TreeNode::new(&format!("отчёт-{}.txt", i))).collect()))
            .child(TreeNode::new("Письма").child(TreeNode::new("старое.eml")))
            .expanded(true),
        TreeNode::new("Музыка").children((1..=12).map(|i| TreeNode::new(&format!("песня {:02}.mp3", i))).collect()),
        TreeNode::new("Видео"),
        TreeNode::new("Архив").child(TreeNode::new("2020").child(TreeNode::new("январь"))),
    ];
    let t = TreeView::new(w.interior(), roots, Some(v), h);
    w.add(t);
    w
}

#[test]
fn treeview_start() {
    snap("treeview_start", tree_window(), vec![]);
}

#[test]
fn treeview_expand() {
    // Раскрыть «Отчёты», спуститься, раскрыть «Музыку» и пролистать.
    let mut input = vec![key(Key::Down), key(Key::Right), key(Key::Right)];
    input.extend(times(10, Key::Down));
    input.extend([key(Key::Right), key(Key::PgDn)]);
    snap("treeview_expand", tree_window(), input);
}

#[test]
fn treeview_search() {
    // Поиск по буквам: «В» — «Видео», ещё «А» — нет такого, «Архив».
    let input = vec![ch('в'), ch('а'), key(Key::End), key(Key::Home)];
    snap("treeview_search", tree_window(), input);
}

// ----------------------------------------------------------------------
// Outline
// ----------------------------------------------------------------------

fn outline_window() -> Window {
    let (mut w, v, h) = window("План", true);
    let roots = vec![
        Node::with_children("Глава 1", (1..=5).map(|i| Node::new(&format!("Раздел 1.{}", i))).collect(), true),
        Node::with_children("Глава 2", (1..=20).map(|i| Node::new(&format!("Раздел 2.{}", i))).collect(), false),
        Node::new("Приложение"),
    ];
    let o = Outline::new(w.interior(), h, Some(v), roots);
    w.add(o);
    w
}

#[test]
fn outline_keys() {
    let mut input = times(6, Key::Down);
    input.extend([ch('+'), key(Key::PgDn), key(Key::Up)]);
    snap("outline_keys", outline_window(), input);
}

// ----------------------------------------------------------------------
// HexView
// ----------------------------------------------------------------------

fn hex_window() -> Window {
    let (mut w, v, _) = window("Байты", false);
    let data: Vec<u8> = (0..1000u32).map(|i| (i * 37 % 256) as u8).collect();
    let hv = HexView::new(w.interior(), data, Some(v));
    w.add(hv);
    w
}

#[test]
fn hexview_keys() {
    let mut input = times(3, Key::Down);
    input.extend([key(Key::Right), key(Key::PgDn), key(Key::PgDn), key(Key::End)]);
    snap("hexview_keys", hex_window(), input);
}

#[test]
fn hexview_end() {
    snap("hexview_end", hex_window(), vec![ckey(Key::End), key(Key::Up)]);
}

// ----------------------------------------------------------------------
// CommandPalette
// ----------------------------------------------------------------------

fn palette_window() -> Window {
    let w0 = Window::new(Rect::new(0, 0, W as i32, H as i32), "Команды", 1);
    let mut w = w0;
    let cmds: Vec<PaletteCommand> = (1..=30)
        .map(|i| PaletteCommand {
            title: format!("Команда номер {}", i),
            category: if i % 2 == 0 { "Файл".into() } else { "Окно › Расположить".into() },
            command: 1000 + i as u16,
            key: if i % 5 == 0 { format!("F{}", i / 5) } else { String::new() },
        })
        .collect();
    let p = CommandPalette::new(w.interior(), cmds);
    w.add(p);
    w
}

#[test]
fn palette_keys() {
    let mut input = times(5, Key::Down);
    input.extend([key(Key::PgDn), key(Key::Up)]);
    snap("palette_keys", palette_window(), input);
}

#[test]
fn palette_filter() {
    let mut input = typed("ф1");
    input.push(key(Key::Down));
    snap("palette_filter", palette_window(), input);
}

// ----------------------------------------------------------------------
// Editor
// ----------------------------------------------------------------------

fn editor_window() -> Window {
    let (mut w, v, h) = window("Текст", true);
    let mut e = Editor::new(w.interior(), h, Some(v), None);
    let text: Vec<String> = (1..=40)
        .map(|i| format!("Строка {}:\tтекст с табуляцией и довольно длинным хвостом, чтобы выйти за край {}", i, "ж".repeat(i % 7)))
        .collect();
    e.set_text(&text.join("\n"));
    w.add(e);
    w
}

#[test]
fn editor_start() {
    snap("editor_start", editor_window(), vec![]);
}

#[test]
fn editor_keys() {
    let mut input = times(5, Key::Down);
    input.extend([key(Key::End), key(Key::PgDn)]);
    input.extend(typed("ввод"));
    input.extend([key(Key::Enter), key(Key::Tab)]);
    input.extend(typed("ещё"));
    snap("editor_keys", editor_window(), input);
}

#[test]
fn editor_select() {
    let shift = |k| RawEvent::Key(KeyEvent::new(k, Mods::SHIFT));
    let input = vec![key(Key::Down), shift(Key::Down), shift(Key::Down), shift(Key::Right), shift(Key::Right), ckey(Key::End)];
    snap("editor_select", editor_window(), input);
}

// ----------------------------------------------------------------------
// FilePanel
// ----------------------------------------------------------------------

/// Каталог с файлами, у которых заданы размеры и одна и та же дата.
fn panel_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tv-snap-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("каталог")).unwrap();
    std::fs::create_dir_all(d.join("src")).unwrap();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let files = [("readme.md", 1200u64), ("main.rs", 30_000), ("фото.png", 12_345_678), ("архив.zip", 999), ("z.o", 5), ("Cargo.toml", 400)];
    for (f, n) in files {
        let file = std::fs::File::create(d.join(f)).unwrap();
        file.set_len(n).unwrap();
        file.set_modified(t).unwrap();
    }
    for i in 1..=20 {
        let file = std::fs::File::create(d.join(format!("data{:02}.bin", i))).unwrap();
        file.set_len(i * 100).unwrap();
        file.set_modified(t).unwrap();
    }
    d
}

/// Прячет то, что зависит от машины: путь к временному каталогу в рамке
/// панели (его длина и вид разные на разных системах) и даты (они
/// показываются в местном часовом поясе).
fn mask_panel(s: String) -> String {
    let mut s = s;
    if s.contains("tv-snap") {
        if let (Some(a), Some(b)) = (s.find("╔═ "), s.rfind("═╗")) {
            s = format!("{}╔═ <путь>{}", &s[..a], &s[b..]);
        }
    }
    mask_dates(&mask_dates_with(&s, "dd.dd.dddd dd:dd:dd"))
}

/// Заменяет цифры в датах вида `дд.мм.гг чч:мм` на `#`.
fn mask_dates(s: &str) -> String {
    mask_dates_with(s, "dd.dd.dd dd:dd")
}

/// Заменяет на `#` цифры в местах, где строка совпала с шаблоном
/// (`d` в шаблоне — любая цифра).
fn mask_dates_with(s: &str, pat: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let pat: Vec<char> = pat.chars().collect();
    let mut out = c.clone();
    let mut i = 0;
    while i + pat.len() <= c.len() {
        let hit = pat.iter().enumerate().all(|(k, p)| if *p == 'd' { c[i + k].is_ascii_digit() } else { c[i + k] == *p });
        if hit {
            for (k, p) in pat.iter().enumerate() {
                if *p == 'd' {
                    out[i + k] = '#';
                }
            }
            i += pat.len();
        } else {
            i += 1;
        }
    }
    out.into_iter().collect()
}

fn panel_snap(name: &str, input: Vec<RawEvent>) {
    let dir = panel_dir(name);
    let mut w = Window::new(Rect::new(0, 0, W as i32, H as i32), "Панель", 1);
    let p = FilePanel::new(w.interior(), &dir);
    w.add(p);
    let app = run(w, input);
    let text = render(&app, &mask_panel);
    let _ = std::fs::remove_dir_all(&dir);
    check(name, &text);
}

#[test]
fn filepanel_start() {
    panel_snap("filepanel_start", vec![]);
}

#[test]
fn filepanel_keys() {
    let mut input = times(4, Key::Down);
    input.extend([key(Key::PgDn), key(Key::Up), key(Key::Ins), key(Key::Ins)]);
    panel_snap("filepanel_keys", input);
}

#[test]
fn filepanel_end() {
    // Курсор в конце снова на «..»: строка сведений о файле зависит от
    // системы (права `rw` в Windows и `rwxr-xr-x` в Unix).
    panel_snap("filepanel_end", vec![key(Key::End), key(Key::Up), key(Key::Home)]);
}
