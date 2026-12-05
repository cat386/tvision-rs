//! Терминал по сценарию: программа работает как обычно, но клавиши
//! «нажимает» сценарий, а экран по команде `shot:` сохраняется в SVG.
//!
//! Так снимают экраны для документации прямо с настоящих программ, ничего
//! в них не меняя: [`crate::Program::with_terminal`] берёт этот терминал,
//! если задана переменная окружения [`SCRIPT_ENV`].
//!
//! ```text
//! TVISION_SCRIPT='size:80x25 F10 Down shot:menu Esc "Анна" Enter shot:done' \
//! TVISION_SHOTS=docs/shots  cargo run --example my_app
//! ```
//!
//! Слова сценария (через пробелы):
//!
//! | Слово | Что делает |
//! |-------|-----------|
//! | `size:80x25` | размер экрана (только первым словом; по умолчанию 80×25) |
//! | `F1`…`F12`, `Enter`, `Esc`, `Tab`, `BackTab`, `Backspace`, `Up`, `Down`, `Left`, `Right`, `Home`, `End`, `PgUp`, `PgDn`, `Ins`, `Del`, `Space` | клавиша |
//! | `Alt+X`, `Ctrl+N`, `Shift+Tab`, `Ctrl+Shift+Left` | клавиша с модификаторами |
//! | `"текст"` | набрать текст (каждый символ — нажатие) |
//! | `click:x,y` | щелчок левой кнопкой мыши |
//! | `wait:мс` | подождать (таймеры, анимация) |
//! | `shot:имя` | сохранить экран в `имя.svg` |
//! | `shot:имя@x,y,ш,в` | сохранить часть экрана: левый верхний угол и размер |
//!
//! Перед снимком терминал несколько раз «бездействует», чтобы программа
//! обработала все нажатия и перерисовала экран. Когда сценарий кончается,
//! программа завершается (`exit(0)`): закрывать окна и отвечать на вопросы
//! «сохранить?» сценарию не нужно.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{Backend, RawEvent};
use crate::drawbuf::ScreenBuffer;
use crate::event::{Key, KeyEvent, Mods};
use crate::geometry::{Point, Rect};

/// Переменная окружения со сценарием.
pub const SCRIPT_ENV: &str = "TVISION_SCRIPT";
/// Переменная окружения с каталогом для снимков (по умолчанию — текущий).
pub const SHOTS_ENV: &str = "TVISION_SHOTS";

/// Шаг сценария.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Key(KeyEvent),
    Click(Point),
    Wait(Duration),
    Shot { name: String, area: Option<Rect> },
}

/// Терминал, который выполняет сценарий (см. [описание модуля](self)).
pub struct ScriptBackend {
    size: Point,
    steps: VecDeque<Step>,
    dir: PathBuf,
    frame: Option<ScreenBuffer>,
    idle: usize,
    wait_until: Option<Instant>,
    /// Отпускание кнопки мыши после щелчка.
    pending_release: Option<RawEvent>,
    /// Сохранённые снимки (пути) — для проверок.
    pub saved: Vec<PathBuf>,
    /// Завершать процесс, когда сценарий кончился (по умолчанию да; в
    /// тестах — нет: тогда `read` просто возвращает `None`).
    pub exit_at_end: bool,
}

fn key_by_name(name: &str) -> Option<Key> {
    Some(match name.to_ascii_lowercase().as_str() {
        "enter" => Key::Enter,
        "esc" => Key::Esc,
        "tab" => Key::Tab,
        "backtab" => Key::BackTab,
        "backspace" => Key::Backspace,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pgup" => Key::PgUp,
        "pgdn" => Key::PgDn,
        "ins" => Key::Ins,
        "del" => Key::Del,
        "space" => Key::Char(' '),
        n if n.starts_with('f') && n.len() > 1 => match n[1..].parse::<u8>() {
            Ok(k @ 1..=12) => Key::F(k),
            _ => return None,
        },
        _ => {
            let mut cs = name.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => Key::Char(c),
                _ => return None,
            }
        }
    })
}

/// `Alt+X`, `Ctrl+Shift+Left`, `F2`.
fn parse_key(word: &str) -> Option<KeyEvent> {
    let mut mods = Mods::NONE;
    let parts: Vec<&str> = word.split('+').collect();
    let (last, prefix) = parts.split_last()?;
    for m in prefix {
        match m.to_ascii_lowercase().as_str() {
            "alt" => mods.alt = true,
            "ctrl" => mods.ctrl = true,
            "shift" => mods.shift = true,
            _ => return None,
        }
    }
    let mut key = key_by_name(last)?;
    if mods.shift && key == Key::Tab {
        key = Key::BackTab;
        mods.shift = false;
    }
    if let Key::Char(c) = key {
        if mods.alt || mods.ctrl {
            key = Key::Char(c.to_ascii_lowercase());
        }
    }
    Some(KeyEvent::new(key, mods))
}

fn nums(s: &str) -> Option<Vec<i32>> {
    s.split(',').map(|n| n.trim().parse().ok()).collect()
}

/// Разбить сценарий на слова; `"…"` — одно слово (внутри `\"` и `\\`).
fn words(script: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cs = script.chars().peekable();
    while let Some(&c) = cs.peek() {
        if c.is_whitespace() {
            cs.next();
            continue;
        }
        let mut w = String::new();
        if c == '"' {
            w.push(cs.next().unwrap_or('"'));
            loop {
                match cs.next() {
                    Some('\\') => w.push(cs.next().ok_or("сценарий: «\\» в конце текста")?),
                    Some('"') => break,
                    Some(c) => w.push(c),
                    None => return Err("сценарий: не закрыта кавычка".into()),
                }
            }
        } else {
            while let Some(&c) = cs.peek() {
                if c.is_whitespace() {
                    break;
                }
                w.push(c);
                cs.next();
            }
        }
        out.push(w);
    }
    Ok(out)
}

impl ScriptBackend {
    /// Разобрать сценарий. Снимки пишутся в `dir`.
    pub fn parse(script: &str, dir: impl Into<PathBuf>) -> Result<ScriptBackend, String> {
        let mut size = Point::new(80, 25);
        let mut steps = VecDeque::new();
        for (i, w) in words(script)?.into_iter().enumerate() {
            if let Some(text) = w.strip_prefix('"') {
                steps.extend(text.chars().map(|c| Step::Key(KeyEvent::new(Key::Char(c), Mods::NONE))));
            } else if let Some(s) = w.strip_prefix("size:") {
                let (x, y) = s.split_once('x').ok_or_else(|| format!("сценарий: размер «{s}» — нужно 80x25"))?;
                match (x.parse(), y.parse()) {
                    (Ok(x), Ok(y)) if i == 0 && x > 0 && y > 0 => size = Point::new(x, y),
                    _ => return Err(format!("сценарий: «{w}» — размер задаётся первым словом, например size:80x25")),
                }
            } else if let Some(s) = w.strip_prefix("click:") {
                match nums(s).as_deref() {
                    Some([x, y]) => steps.push_back(Step::Click(Point::new(*x, *y))),
                    _ => return Err(format!("сценарий: «{w}» — нужно click:x,y")),
                }
            } else if let Some(s) = w.strip_prefix("wait:") {
                let ms = s.parse().map_err(|_| format!("сценарий: «{w}» — нужно wait:мс"))?;
                steps.push_back(Step::Wait(Duration::from_millis(ms)));
            } else if let Some(s) = w.strip_prefix("shot:") {
                let (name, area) = match s.split_once('@') {
                    None => (s, None),
                    Some((name, a)) => match nums(a).as_deref() {
                        Some([x, y, w, h]) => (name, Some(Rect::new(*x, *y, x + w, y + h))),
                        _ => return Err(format!("сценарий: «{w}» — нужно shot:имя@x,y,ширина,высота")),
                    },
                };
                if name.is_empty() || name.contains(['/', '\\']) {
                    return Err(format!("сценарий: «{w}» — нужно имя файла без каталога"));
                }
                steps.push_back(Step::Shot { name: name.to_string(), area });
            } else {
                let k = parse_key(&w).ok_or_else(|| format!("сценарий: непонятное слово «{w}»"))?;
                steps.push_back(Step::Key(k));
            }
        }
        Ok(ScriptBackend {
            size,
            steps,
            dir: dir.into(),
            frame: None,
            idle: 0,
            wait_until: None,
            pending_release: None,
            saved: Vec::new(),
            exit_at_end: true,
        })
    }

    /// Терминал из переменных окружения [`SCRIPT_ENV`] и [`SHOTS_ENV`]
    /// (`None` — сценарий не задан).
    pub fn from_env() -> Option<Result<ScriptBackend, String>> {
        let script = std::env::var(SCRIPT_ENV).ok()?;
        let dir = std::env::var(SHOTS_ENV).unwrap_or_else(|_| ".".into());
        Some(ScriptBackend::parse(&script, dir))
    }

    /// Шаги, которые ещё не выполнены.
    pub fn remaining(&self) -> usize {
        self.steps.len()
    }

    fn save(&mut self, name: &str, area: Option<Rect>) {
        let Some(frame) = &self.frame else { return };
        let shot = match area {
            Some(r) => frame.crop(r),
            None => frame.clone(),
        };
        let path = self.dir.join(format!("{name}.svg"));
        if let Err(e) = std::fs::create_dir_all(&self.dir).and_then(|_| std::fs::write(&path, shot.to_svg())) {
            eprintln!("снимок {}: {e}", path.display());
        }
        self.saved.push(path);
    }
}

impl Backend for ScriptBackend {
    fn size(&self) -> Point {
        self.size
    }

    fn read(&mut self, _timeout: Duration) -> Option<RawEvent> {
        if let Some(up) = self.pending_release.take() {
            return Some(up);
        }
        if let Some(t) = self.wait_until {
            if Instant::now() < t {
                std::thread::sleep(Duration::from_millis(10));
                return None;
            }
            self.wait_until = None;
        }
        match self.steps.front().cloned() {
            None => {
                if self.exit_at_end {
                    std::process::exit(0);
                }
                None
            }
            Some(Step::Key(k)) => {
                self.steps.pop_front();
                self.idle = 0;
                Some(RawEvent::Key(k))
            }
            Some(Step::Click(pos)) => {
                // Нажатие сейчас, отпускание — следующим чтением.
                self.steps.pop_front();
                self.idle = 0;
                let up = RawEvent::Mouse { pos, buttons: 0, mods: Mods::NONE, wheel: 0 };
                self.pending_release = Some(up);
                Some(RawEvent::Mouse { pos, buttons: 1, mods: Mods::NONE, wheel: 0 })
            }
            Some(Step::Wait(d)) => {
                self.steps.pop_front();
                self.wait_until = Some(Instant::now() + d);
                None
            }
            Some(Step::Shot { name, area }) => {
                // Сначала дать программе всё обработать и перерисовать.
                self.idle += 1;
                if self.idle < 4 {
                    return None;
                }
                self.idle = 0;
                self.steps.pop_front();
                self.save(&name, area);
                None
            }
        }
    }

    fn flush(&mut self, screen: &ScreenBuffer, _cursor: Option<Point>, _insert: bool) {
        self.frame = Some(screen.clone());
    }

    fn last_frame(&self) -> Option<&ScreenBuffer> {
        self.frame.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn parses_words() {
        let b = ScriptBackend::parse(r#"size:40x10 F10 Alt+X Ctrl+N Shift+Tab "а б" click:3,4 wait:5 shot:x shot:y@1,2,3,4"#, ".").unwrap();
        assert_eq!(b.size, Point::new(40, 10));
        let s: Vec<Step> = b.steps.into_iter().collect();
        assert_eq!(s[0], Step::Key(kb::F10));
        assert_eq!(s[1], Step::Key(KeyEvent::new(Key::Char('x'), Mods::ALT)));
        assert_eq!(s[2], Step::Key(KeyEvent::new(Key::Char('n'), Mods::CTRL)));
        assert_eq!(s[3], Step::Key(KeyEvent::new(Key::BackTab, Mods::NONE)));
        assert_eq!(s[4], Step::Key(KeyEvent::new(Key::Char('а'), Mods::NONE)));
        assert_eq!(s[5], Step::Key(KeyEvent::new(Key::Char(' '), Mods::NONE)));
        assert_eq!(s[7], Step::Click(Point::new(3, 4)));
        assert_eq!(s[8], Step::Wait(Duration::from_millis(5)));
        assert_eq!(s[10], Step::Shot { name: "y".into(), area: Some(Rect::new(1, 2, 4, 6)) });
        for bad in ["Hyper+X", "\"open", "shot:a/b", "click:1", "F13", "F1 size:10x10"] {
            assert!(ScriptBackend::parse(bad, ".").is_err(), "{bad}");
        }
    }

    #[test]
    fn runs_program_and_saves_shots() {
        let dir = std::env::temp_dir().join(format!("tv-script-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut b = ScriptBackend::parse(r#"size:40x12 shot:empty Enter "Да" shot:part@0,0,10,2"#, &dir).unwrap();
        b.exit_at_end = false;
        let status = vec![StatusDef::all(vec![StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT)])];
        let mut app = Program::new(Box::new(b), None, Some(status));
        for _ in 0..30 {
            app.pump(&mut program::NoHandler);
        }
        let full = std::fs::read_to_string(dir.join("empty.svg")).unwrap();
        assert!(full.contains("viewBox=\"0 0 360 216\"") && full.contains("Выход"));
        let part = std::fs::read_to_string(dir.join("part.svg")).unwrap();
        assert!(part.contains("viewBox=\"0 0 90 36\""));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
