//! Сравнение текстов (`DiffView`): два текста рядом, строка к строке, с
//! подсветкой добавленного, удалённого и изменённого.
//!
//! ```text
//!   1   fn main() {             │  1   fn main() {
//!   2 - println!("Привет");     │  2 ~ println!("Здравствуй");
//!                               │  3 + println!("мир");
//!   3   }                       │  4   }
//! ```
//!
//! Строки сопоставляются по наибольшей общей подпоследовательности (LCS):
//! совпавшие стоят друг напротив друга, удалённые слева, добавленные
//! справа, а подряд идущие удаление и добавление показываются как
//! изменение (`~`). Функция [`diff_lines`] доступна и отдельно — например,
//! чтобы посчитать изменения без показа.
//!
//! Клавиши: ↑ ↓ PgUp PgDn Ctrl+Home Ctrl+End — прокрутка, ← → — по
//! горизонтали, F8 / Shift+F8 (или `n` / `p`) — к следующему / предыдущему
//! изменению. Обе половины прокручиваются вместе.

use crate::color::Attr;
use crate::drawbuf::DrawBuffer;
use crate::event::{Event, Key, Mods};
use crate::geometry::Rect;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, View, ViewId, ViewState};
use crate::widgets::Scroller;

/// Вид строки сравнения.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    /// Одинаковые строки.
    Same,
    /// Есть только слева (удалена).
    Removed,
    /// Есть только справа (добавлена).
    Added,
    /// Строка изменена: слева старая, справа новая.
    Changed,
}

/// Строка сравнения: номера строк слева и справа (от нуля), если они есть.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: DiffKind,
    pub left: Option<usize>,
    pub right: Option<usize>,
}

/// Наибольшее число строк, для которых строится точное сравнение
/// (`n × m`). Для больших текстов совпадения ищутся только в общих начале
/// и конце, а середина считается изменённой.
pub const DIFF_MAX_CELLS: usize = 16_000_000;

/// Построчное сравнение `a` (старый текст) и `b` (новый).
pub fn diff_lines<S: AsRef<str>>(a: &[S], b: &[S]) -> Vec<DiffRow> {
    // Общие начало и конец отрезаем сразу — так быстрее и для больших текстов.
    let eq = |i: usize, j: usize| a[i].as_ref() == b[j].as_ref();
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && eq(pre, pre) {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && eq(a.len() - 1 - suf, b.len() - 1 - suf) {
        suf += 1;
    }
    let (n, m) = (a.len() - pre - suf, b.len() - pre - suf);
    let mut ops: Vec<DiffKind> = Vec::with_capacity(n + m);
    if n > 0 && m > 0 && n * m <= DIFF_MAX_CELLS {
        // Таблица LCS с конца: lcs[i][j] — длина для a[i..], b[j..].
        let w = m + 1;
        let mut lcs = vec![0u32; (n + 1) * w];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * w + j] = if eq(pre + i, pre + j) { lcs[(i + 1) * w + j + 1] + 1 } else { lcs[(i + 1) * w + j].max(lcs[i * w + j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if eq(pre + i, pre + j) {
                ops.push(DiffKind::Same);
                i += 1;
                j += 1;
            } else if lcs[(i + 1) * w + j] >= lcs[i * w + j + 1] {
                ops.push(DiffKind::Removed);
                i += 1;
            } else {
                ops.push(DiffKind::Added);
                j += 1;
            }
        }
        ops.extend(std::iter::repeat_n(DiffKind::Removed, n - i));
        ops.extend(std::iter::repeat_n(DiffKind::Added, m - j));
    } else {
        ops.extend(std::iter::repeat_n(DiffKind::Removed, n));
        ops.extend(std::iter::repeat_n(DiffKind::Added, m));
    }

    // Строки: начало, середина (с объединением удалений и добавлений в
    // изменения), конец.
    let mut rows: Vec<DiffRow> = (0..pre).map(|i| DiffRow { kind: DiffKind::Same, left: Some(i), right: Some(i) }).collect();
    let (mut li, mut ri) = (pre, pre);
    let mut k = 0;
    while k < ops.len() {
        if ops[k] == DiffKind::Same {
            rows.push(DiffRow { kind: DiffKind::Same, left: Some(li), right: Some(ri) });
            li += 1;
            ri += 1;
            k += 1;
            continue;
        }
        // Блок изменений: сначала все удаления, потом все добавления.
        let (mut del, mut add) = (0, 0);
        while k < ops.len() && ops[k] != DiffKind::Same {
            if ops[k] == DiffKind::Removed {
                del += 1;
            } else {
                add += 1;
            }
            k += 1;
        }
        for t in 0..del.max(add) {
            let (l, r) = (t < del, t < add);
            let kind = match (l, r) {
                (true, true) => DiffKind::Changed,
                (true, false) => DiffKind::Removed,
                _ => DiffKind::Added,
            };
            rows.push(DiffRow { kind, left: l.then_some(li + t), right: r.then_some(ri + t) });
        }
        li += del;
        ri += add;
    }
    rows.extend((0..suf).map(|t| DiffRow { kind: DiffKind::Same, left: Some(li + t), right: Some(ri + t) }));
    rows
}

/// Цвета сравнения (атрибуты BIOS или 256-цветные).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffColors {
    pub added: Attr,
    pub removed: Attr,
    pub changed: Attr,
    /// Пустое место напротив добавленной или удалённой строки.
    pub filler: Attr,
}

/// Цвета по умолчанию: зелёный, красный, жёлто-коричневый фон.
pub const DEFAULT_DIFF_COLORS: DiffColors = DiffColors { added: 0x2F, removed: 0x4F, changed: 0x6F, filler: 0x08 };

/// Палитра (индексы палитры окна): 1 — одинаковые строки, 2 — номера строк
/// и разделитель.
pub const DIFF_VIEW_PALETTE: &[u8] = b"\x06\x01";

/// Два текста рядом с подсветкой различий.
pub struct DiffView {
    pub vs: ViewState,
    left: Vec<String>,
    right: Vec<String>,
    rows: Vec<DiffRow>,
    /// Прокрутка: `delta.y` — первая видимая строка, `delta.x` — сдвиг текста.
    pub scroller: Scroller,
    pub colors: DiffColors,
}

impl DiffView {
    /// Сравнение `old` (слева) и `new` (справа); полосы прокрутки — по желанию.
    pub fn new(bounds: Rect, old: &str, new: &str, h_scroll: Option<ViewId>, v_scroll: Option<ViewId>) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let mut d = DiffView {
            vs,
            left: Vec::new(),
            right: Vec::new(),
            rows: Vec::new(),
            scroller: Scroller::new(h_scroll, v_scroll),
            colors: DEFAULT_DIFF_COLORS,
        };
        d.set_texts(old, new);
        d
    }

    /// Новые тексты для сравнения.
    pub fn set_texts(&mut self, old: &str, new: &str) {
        self.left = old.lines().map(String::from).collect();
        self.right = new.lines().map(String::from).collect();
        self.rows = diff_lines(&self.left, &self.right);
        self.update_limit();
    }

    pub fn rows(&self) -> &[DiffRow] {
        &self.rows
    }

    /// Сколько строк добавлено, удалено и изменено.
    pub fn stats(&self) -> (usize, usize, usize) {
        let count = |k| self.rows.iter().filter(|r| r.kind == k).count();
        (count(DiffKind::Added), count(DiffKind::Removed), count(DiffKind::Changed))
    }

    /// Номера строк сравнения, где начинаются блоки изменений.
    pub fn hunks(&self) -> Vec<usize> {
        (0..self.rows.len()).filter(|&i| self.rows[i].kind != DiffKind::Same && (i == 0 || self.rows[i - 1].kind == DiffKind::Same)).collect()
    }

    /// Прокрутить к следующему (`forward`) или предыдущему блоку изменений.
    pub fn jump(&mut self, forward: bool) -> bool {
        let top = self.scroller.delta.y as usize;
        let hunks = self.hunks();
        // Над изменением оставляем строку контекста.
        let pos = |h: usize| h.saturating_sub(1);
        let t = if forward { hunks.into_iter().map(pos).find(|&p| p > top) } else { hunks.into_iter().rev().map(pos).find(|&p| p < top) };
        match t {
            Some(t) => {
                let (x, size) = (self.scroller.delta.x, self.vs.size);
                self.scroller.scroll_to(x, t as i32, size);
                true
            }
            None => false,
        }
    }

    fn number_width(&self) -> usize {
        self.left.len().max(self.right.len()).max(1).to_string().len()
    }

    fn update_limit(&mut self) {
        let size = self.vs.size;
        let longest = self.left.iter().chain(&self.right).map(|l| crate::text::str_width(l)).max().unwrap_or(0) as i32;
        let half = self.half_width() as i32;
        self.scroller.set_limit(longest - half + size.x, self.rows.len() as i32, size);
    }

    /// Ширина текста в половине (без номера и значка).
    fn half_width(&self) -> usize {
        let w = self.vs.size.x.max(1) as usize;
        let half = (w - 1) / 2;
        half.saturating_sub(self.number_width() + 3)
    }

    /// Половина строки: номер, значок, текст со сдвигом `dx`.
    fn half_text(&self, line: Option<usize>, side: &[String], mark: char, width: usize, dx: usize) -> String {
        let nw = self.number_width();
        let mut s = String::new();
        if let Some(i) = line {
            s.push_str(&format!("{:>nw$} {} ", i + 1, mark));
            let t: String = side[i].chars().skip(dx).collect();
            s.push_str(crate::text::truncate_width(&t, width.saturating_sub(nw + 3)));
        }
        let sw = crate::text::str_width(&s);
        s.push_str(&" ".repeat(width.saturating_sub(sw)));
        s
    }

    /// Текст видимой строки `y` без цветов (для тестов).
    pub fn line_text(&self, y: i32) -> String {
        let w = self.vs.size.x.max(1) as usize;
        let (lw, rw) = ((w - 1) / 2, w - 1 - (w - 1) / 2);
        let dx = self.scroller.delta.x.max(0) as usize;
        match self.rows.get((self.scroller.delta.y + y) as usize) {
            Some(r) => {
                let (lm, rm) = match r.kind {
                    DiffKind::Same => (' ', ' '),
                    DiffKind::Removed => ('-', ' '),
                    DiffKind::Added => (' ', '+'),
                    DiffKind::Changed => ('~', '~'),
                };
                format!("{}│{}", self.half_text(r.left, &self.left, lm, lw, dx), self.half_text(r.right, &self.right, rm, rw, dx))
            }
            None => format!("{}│{}", " ".repeat(lw), " ".repeat(rw)),
        }
    }
}

impl View for DiffView {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let (normal, gutter) = (dc.color(1), dc.color(2));
        let w = self.vs.size.x.max(0) as usize;
        if w < 3 {
            return;
        }
        let lw = (w - 1) / 2;
        let nw = self.number_width() + 3;
        for y in 0..self.vs.size.y {
            let text = self.line_text(y);
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', normal, w);
            b.move_str_limited(0, &text, normal, w);
            let row = self.rows.get((self.scroller.delta.y + y) as usize);
            let (la, ra) = match row.map(|r| r.kind) {
                Some(DiffKind::Removed) => (Some(self.colors.removed), Some(self.colors.filler)),
                Some(DiffKind::Added) => (Some(self.colors.filler), Some(self.colors.added)),
                Some(DiffKind::Changed) => (Some(self.colors.changed), Some(self.colors.changed)),
                _ => (None, None),
            };
            // Номера строк — цветом разделителя, текст — цветом вида строки.
            for x in 0..w {
                let in_left = x < lw;
                let rel = if in_left { x } else { x.saturating_sub(lw + 1) };
                let attr = if x == lw || rel < nw - 2 {
                    gutter
                } else {
                    match if in_left { la } else { ra } {
                        Some(a) => a,
                        None => normal,
                    }
                };
                b.put_attribute(x, attr);
            }
            dc.write_line(0, y, self.vs.size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        DIFF_VIEW_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let size = self.vs.size;
        let focused = self.vs.is_focused();
        if let Event::KeyDown(k) = ev {
            if focused {
                let handled = match (k.key, k.mods) {
                    (Key::F(8), Mods::NONE) | (Key::Char('n'), Mods::NONE) => {
                        self.jump(true);
                        true
                    }
                    (Key::F(8), Mods::SHIFT) | (Key::Char('p'), Mods::NONE) => {
                        self.jump(false);
                        true
                    }
                    (Key::Home, Mods::CTRL) => {
                        self.scroller.scroll_to(0, 0, size);
                        true
                    }
                    (Key::End, Mods::CTRL) => {
                        self.scroller.scroll_to(0, self.rows.len() as i32, size);
                        true
                    }
                    _ => false,
                };
                if handled {
                    ev.clear();
                }
            }
        }
        self.scroller.handle(ev, size, focused);
        self.scroller.sync(size, ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.update_limit();
    }
}

/// Позиция начала правой половины (для щелчков и своих надписей сверху).
pub fn diff_right_x(width: i32) -> i32 {
    (width - 1) / 2 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::KeyEvent;
    use crate::view::sf;

    #[test]
    fn lcs_rows() {
        let a = ["a", "b", "c", "d", "e"];
        let b = ["a", "c", "X", "d", "e", "f"];
        let kinds: Vec<_> = diff_lines(&a, &b).iter().map(|r| r.kind).collect();
        use DiffKind::*;
        assert_eq!(kinds, vec![Same, Removed, Same, Added, Same, Same, Added]);
        // Удаление, за которым сразу добавление, — изменение.
        let rows = diff_lines(&["x", "old", "y"], &["x", "new", "y"]);
        assert_eq!(rows[1], DiffRow { kind: Changed, left: Some(1), right: Some(1) });
        assert_eq!(diff_lines::<&str>(&[], &["a"]), vec![DiffRow { kind: Added, left: None, right: Some(0) }]);
        assert!(diff_lines(&["same"], &["same"]).iter().all(|r| r.kind == Same));
    }

    #[test]
    fn view_lines_and_jump() {
        let old = "fn main() {\n    a();\n}\n1\n2\n3\n4\n5\nend";
        let new = "fn main() {\n    b();\n    c();\n}\n1\n2\n3\n4\n5\nEND";
        let mut d = DiffView::new(Rect::new(0, 0, 41, 3), old, new, None, None);
        assert_eq!(d.stats(), (1, 0, 2));
        assert_eq!(d.line_text(1), " 2 ~     a();       │ 2 ~     b();       ");
        assert_eq!(d.line_text(2), "                    │ 3 +     c();       ");
        assert_eq!(d.hunks(), vec![1, 9]);
        d.vs.state |= sf::SELECTED | sf::FOCUSED;
        let mut ctx = Ctx::new();
        d.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::F(8), Mods::NONE)), &mut ctx);
        // Блок в строке 9, над ним — строка контекста (8), но строк всего 10
        // при высоте 3 — прокрутка упирается в 7.
        assert_eq!(d.scroller.delta.y, 7);
        d.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::Char('p'), Mods::NONE)), &mut ctx);
        assert_eq!(d.scroller.delta.y, 0);
    }
}
