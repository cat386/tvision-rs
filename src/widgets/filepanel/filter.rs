//! Шаблоны имён (glob) и фильтр вкладки `FileFilter`.

/// Совпадает ли имя с glob-шаблоном: `*`, `?`, `[abc]`, `[a-z]`, `[!x]`.
pub fn glob_match(pattern: &str, name: &str, case_sensitive: bool) -> bool {
    let fold = |s: &str| {
        if case_sensitive {
            s.to_string()
        } else {
            s.to_lowercase()
        }
    };
    let p: Vec<char> = fold(pattern).chars().collect();
    let n: Vec<char> = fold(name).chars().collect();
    glob_rec(&p, &n)
}

fn glob_rec(p: &[char], n: &[char]) -> bool {
    let (mut pi, mut ni) = (0, 0);
    // Последняя звёздочка и место в имени, с которого она «съедает» символы.
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ni));
                    pi += 1;
                    continue;
                }
                '?' => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                '[' => {
                    if let Some((ok, len)) = class_match(&p[pi..], n[ni]) {
                        if ok {
                            pi += len;
                            ni += 1;
                            continue;
                        }
                    } else if p[pi] == n[ni] {
                        pi += 1;
                        ni += 1;
                        continue;
                    }
                }
                c if c == n[ni] => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star {
            Some((sp, sn)) => {
                pi = sp + 1;
                ni = sn + 1;
                star = Some((sp, sn + 1));
            }
            None => return false,
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// `[...]` в начале `p`: (совпало ли с `c`, длина класса). `None` — не класс.
fn class_match(p: &[char], c: char) -> Option<(bool, usize)> {
    let end = p.iter().skip(2).position(|&x| x == ']')? + 2;
    let body = &p[1..end];
    let (neg, body) = match body.first() {
        Some('!') | Some('^') => (true, &body[1..]),
        _ => (false, body),
    };
    let mut ok = false;
    let mut i = 0;
    while i < body.len() {
        if i + 2 < body.len() && body[i + 1] == '-' {
            if body[i] <= c && c <= body[i + 2] {
                ok = true;
            }
            i += 3;
        } else {
            if body[i] == c {
                ok = true;
            }
            i += 1;
        }
    }
    Some((ok != neg, end + 1))
}

/// Фильтр вкладки: что скрыть (как в lfm). Пустой — ничего не скрывает.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileFilter {
    text: String,
    hide: Vec<String>,
    keep: Vec<String>,
}

impl FileFilter {
    /// Разобрать строку `*.o,*.tmp,!keep*`.
    pub fn parse(text: &str) -> FileFilter {
        let mut f = FileFilter { text: text.trim().to_string(), ..Default::default() };
        for part in text.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
            match part.strip_prefix('!') {
                Some(k) if !k.is_empty() => f.keep.push(k.to_string()),
                Some(_) => {}
                None => f.hide.push(part.to_string()),
            }
        }
        f
    }

    /// Исходная строка.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.hide.is_empty()
    }

    /// Скрыть ли файл с этим именем.
    pub fn hides(&self, name: &str) -> bool {
        let cs = !cfg!(windows);
        self.hide.iter().any(|p| glob_match(p, name, cs)) && !self.keep.iter().any(|p| glob_match(p, name, cs))
    }
}
