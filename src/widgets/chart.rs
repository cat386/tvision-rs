//! Маленькие графики из символов: [`Sparkline`] (строка-«искра» `▁▂▄█▆▃`)
//! и [`BarChart`] (горизонтальные столбики с подписями).
//!
//! Оба рисуются символами блоков Юникода с точностью до 1/8 клетки, поэтому
//! даже в строке высотой в одну клетку видно восемь уровней. Данные можно
//! менять в любой момент (`set_values`, `push`) — график перерисуется на
//! следующем кадре.
//!
//! ```text
//!  ЦП  ▁▂▂▃▅▇█▆▅▃▂▁▁▂▃     Москва   ████████████▌ 12.5
//!                          Казань   ██████▏        6.1
//! ```

use crate::color::{self, Attr};
use crate::drawbuf::DrawBuffer;
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{DrawCtx, Value, View, ViewState};

/// Палитра графиков (индексы палитры диалога): 1 — фон и подписи (как
/// статический текст), 2 — столбики (как выбранная строка списка).
pub const CHART_PALETTE: &[u8] = b"\x06\x1B";

/// Вертикальные доли клетки снизу вверх: 1/8 … 8/8.
const VBLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
/// Горизонтальные доли клетки слева направо: 1/8 … 7/8.
const HBLOCKS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];

/// Цвет символа-блока: цвет текста = цвет столбика, фон = фон графика.
fn bar_attr(bg: Attr, bar: Attr) -> Attr {
    if color::is_fg256(bar) {
        color::with_fg256(bg, color::fg256(bar))
    } else {
        color::with_fore(bg, color::fore(bar))
    }
}

/// Строка-«искра»: ряд значений как столбики высотой 1/8…8/8 клетки (или
/// нескольких клеток, если представление выше одной строки). Показывает
/// последние значения, которые помещаются по ширине, — удобно для
/// «живых» графиков (загрузка процессора, скорость сети).
pub struct Sparkline {
    pub vs: ViewState,
    values: Vec<f64>,
    /// Наибольшее значение шкалы; `None` — по самому большому видимому значению.
    pub max: Option<f64>,
    /// Наименьшее значение шкалы (по умолчанию 0).
    pub min: f64,
    /// Сколько значений хранить для `push` (старые выбрасываются).
    pub capacity: usize,
    /// Свой цвет столбиков вместо палитры.
    pub color: Option<Attr>,
}

impl Sparkline {
    pub fn new(bounds: Rect) -> Self {
        Sparkline { vs: ViewState::new(bounds), values: Vec::new(), max: None, min: 0.0, capacity: 256, color: None }
    }

    /// Начальные значения.
    pub fn with_values(mut self, v: &[f64]) -> Self {
        self.set_values(v);
        self
    }

    /// Постоянная шкала `min..=max` (иначе — по наибольшему значению).
    pub fn with_range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = Some(max);
        self
    }

    /// Свой цвет столбиков (атрибут BIOS или 256-цветный).
    pub fn with_color(mut self, a: Attr) -> Self {
        self.color = Some(a);
        self
    }

    pub fn set_values(&mut self, v: &[f64]) {
        self.values = v.to_vec();
        self.trim();
    }

    /// Добавить значение справа (старые сдвигаются влево).
    pub fn push(&mut self, v: f64) {
        self.values.push(v);
        self.trim();
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    fn trim(&mut self) {
        if self.values.len() > self.capacity {
            let extra = self.values.len() - self.capacity;
            self.values.drain(..extra);
        }
    }

    /// Видимые значения (последние, что помещаются по ширине).
    fn visible(&self) -> &[f64] {
        let w = self.vs.size.x.max(0) as usize;
        &self.values[self.values.len().saturating_sub(w)..]
    }

    /// Высота столбика в восьмых долях клетки при высоте графика `rows`.
    fn eighths(&self, v: f64, top: f64, rows: usize) -> usize {
        let span = top - self.min;
        if span <= 0.0 || !v.is_finite() {
            return 0;
        }
        let f = ((v - self.min) / span).clamp(0.0, 1.0);
        let e = (f * (rows * 8) as f64).round() as usize;
        // Ненулевое значение видно хотя бы как 1/8.
        if e == 0 && v > self.min {
            1
        } else {
            e
        }
    }

    /// Текст графика (по строке на ряд) — для тестов и отладки.
    pub fn render_text(&self) -> Vec<String> {
        let rows = self.vs.size.y.max(1) as usize;
        let vis = self.visible();
        let top = self.max.unwrap_or_else(|| vis.iter().cloned().fold(f64::MIN, f64::max));
        let mut out = vec![String::new(); rows];
        for &v in vis {
            let e = self.eighths(v, top, rows);
            for (r, line) in out.iter_mut().enumerate() {
                // Ряд `r` сверху; снизу у него номер `rows - 1 - r`.
                let below = (rows - 1 - r) * 8;
                let ch = if e >= below + 8 {
                    '█'
                } else if e > below {
                    VBLOCKS[e - below - 1]
                } else {
                    ' '
                };
                line.push(ch);
            }
        }
        out
    }
}

impl View for Sparkline {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(20, 1))
    }
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let bg = dc.color(1);
        let bar = bar_attr(bg, self.color.unwrap_or_else(|| dc.color(2)));
        let w = self.vs.size.x.max(0) as usize;
        for (y, line) in self.render_text().iter().enumerate() {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', bg, w);
            // Значения прижаты вправо: новые — у правого края.
            let n = line.chars().count();
            b.move_str_limited(w.saturating_sub(n), line, bar, w);
            dc.write_line(0, y as i32, self.vs.size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        CHART_PALETTE
    }

    fn has_data(&self) -> bool {
        false
    }

    fn get_data(&self) -> Value {
        Value::None
    }
}

/// Один столбик [`BarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    pub value: f64,
    /// Свой цвет этого столбика.
    pub color: Option<Attr>,
}

impl Bar {
    pub fn new(label: &str, value: f64) -> Self {
        Bar { label: label.into(), value, color: None }
    }

    pub fn with_color(mut self, a: Attr) -> Self {
        self.color = Some(a);
        self
    }
}

/// Горизонтальная столбчатая диаграмма: слева подпись, затем столбик,
/// справа число. Строка на столбик; лишние столбики не рисуются.
pub struct BarChart {
    pub vs: ViewState,
    pub bars: Vec<Bar>,
    /// Наибольшее значение шкалы; `None` — по самому большому столбику.
    pub max: Option<f64>,
    /// Знаков после запятой у чисел.
    pub decimals: usize,
    /// Приписка к числам (`" МБ"`, `"%"`).
    pub suffix: String,
    /// Показывать числа справа.
    pub show_values: bool,
}

impl BarChart {
    pub fn new(bounds: Rect) -> Self {
        BarChart { vs: ViewState::new(bounds), bars: Vec::new(), max: None, decimals: 0, suffix: String::new(), show_values: true }
    }

    /// Столбики из пар «подпись — значение».
    pub fn with_bars(mut self, bars: &[(&str, f64)]) -> Self {
        self.bars = bars.iter().map(|(l, v)| Bar::new(l, *v)).collect();
        self
    }

    pub fn with_max(mut self, max: f64) -> Self {
        self.max = Some(max);
        self
    }

    /// Формат чисел: знаков после запятой и приписка.
    pub fn with_format(mut self, decimals: usize, suffix: &str) -> Self {
        self.decimals = decimals;
        self.suffix = suffix.into();
        self
    }

    /// Изменить значение столбика с подписью `label` (или добавить новый).
    pub fn set(&mut self, label: &str, value: f64) {
        match self.bars.iter_mut().find(|b| b.label == label) {
            Some(b) => b.value = value,
            None => self.bars.push(Bar::new(label, value)),
        }
    }

    fn value_text(&self, v: f64) -> String {
        format!("{:.*}{}", self.decimals, v, self.suffix)
    }

    /// Ширины колонок: подписи, столбика, чисел.
    fn columns(&self) -> (usize, usize, usize) {
        let w = self.vs.size.x.max(0) as usize;
        let lw = self.bars.iter().map(|b| str_width(&b.label)).max().unwrap_or(0).min(w / 3);
        let vw = if self.show_values { self.bars.iter().map(|b| str_width(&self.value_text(b.value))).max().unwrap_or(0) } else { 0 };
        let gaps = usize::from(lw > 0) + usize::from(vw > 0);
        let bw = w.saturating_sub(lw + vw + gaps);
        (lw, bw, vw)
    }

    /// Столбик длиной `width` клеток для значения `v`: целые блоки и, возможно,
    /// одна частичная клетка.
    fn bar_text(v: f64, top: f64, width: usize) -> String {
        if top <= 0.0 || v <= 0.0 || !v.is_finite() {
            return String::new();
        }
        let e = ((v / top).clamp(0.0, 1.0) * (width * 8) as f64).round() as usize;
        let mut s: String = std::iter::repeat_n('█', e / 8).collect();
        if !e.is_multiple_of(8) {
            s.push(HBLOCKS[e % 8 - 1]);
        }
        if s.is_empty() {
            s.push('▏'); // ненулевое значение видно всегда
        }
        s
    }

    /// Строки диаграммы без цветов — для тестов.
    pub fn render_text(&self) -> Vec<String> {
        let (lw, bw, vw) = self.columns();
        let top = self.max.unwrap_or_else(|| self.bars.iter().map(|b| b.value).fold(0.0, f64::max));
        self.bars
            .iter()
            .take(self.vs.size.y.max(0) as usize)
            .map(|b| {
                let mut line = String::new();
                if lw > 0 {
                    let l = crate::text::truncate_width(&b.label, lw);
                    line.push_str(l);
                    line.push_str(&" ".repeat(lw - str_width(l) + 1));
                }
                let bar = Self::bar_text(b.value, top, bw);
                line.push_str(&bar);
                if vw > 0 {
                    line.push_str(&" ".repeat(bw - bar.chars().count() + 1));
                    let t = self.value_text(b.value);
                    line.push_str(&" ".repeat(vw - str_width(&t)));
                    line.push_str(&t);
                }
                line
            })
            .collect()
    }
}

impl View for BarChart {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(30, self.bars.len().max(1) as i32))
    }
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let bg = dc.color(1);
        let default_bar = dc.color(2);
        let w = self.vs.size.x.max(0) as usize;
        let (lw, _, _) = self.columns();
        let lines = self.render_text();
        for y in 0..self.vs.size.y.max(0) as usize {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', bg, w);
            if let (Some(line), Some(bar)) = (lines.get(y), self.bars.get(y)) {
                b.move_str_limited(0, line, bg, w);
                // Перекрашиваем столбик: от колонки после подписи до первого пробела.
                let start = if lw > 0 { lw + 1 } else { 0 };
                let attr = bar_attr(bg, bar.color.unwrap_or(default_bar));
                let n = line.chars().skip(start).take_while(|c| *c != ' ').count();
                for x in start..start + n {
                    b.put_attribute(x, attr);
                }
            }
            dc.write_line(0, y as i32, self.vs.size.x, 1, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        CHART_PALETTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparkline_levels() {
        let s = Sparkline::new(Rect::new(0, 0, 8, 1)).with_values(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        // Видны последние 8 значений: 1..=8 из 8 — по восьмой на шаг.
        assert_eq!(s.render_text(), vec!["▁▂▃▄▅▆▇█"]);
        let s = Sparkline::new(Rect::new(0, 0, 3, 2)).with_values(&[2.0, 8.0, 16.0]).with_range(0.0, 16.0);
        // 2 из 16 — четверть нижней клетки, 8 — нижняя клетка целиком.
        assert_eq!(s.render_text(), vec!["  █", "▂██"]);
        let mut s = Sparkline::new(Rect::new(0, 0, 4, 1));
        s.capacity = 3;
        for v in [5.0, 1.0, 2.0, 3.0] {
            s.push(v);
        }
        assert_eq!(s.values(), &[1.0, 2.0, 3.0]);
        // Маленькое ненулевое значение видно хотя бы как ▁.
        let s = Sparkline::new(Rect::new(0, 0, 2, 1)).with_values(&[0.01, 100.0]);
        assert_eq!(s.render_text(), vec!["▁█"]);
    }

    #[test]
    fn bar_chart_layout() {
        let c = BarChart::new(Rect::new(0, 0, 20, 3)).with_bars(&[("Мск", 10.0), ("Казань", 5.0), ("Тверь", 0.0)]);
        // Подписи — 6, числа — 2, столбик — 20 - 6 - 2 - 2 = 10 клеток.
        assert_eq!(c.columns(), (6, 10, 2));
        let t = c.render_text();
        assert_eq!(t[0], "Мск    ██████████ 10");
        assert_eq!(t[1], "Казань █████       5");
        assert_eq!(t[2], "Тверь              0");
        assert_eq!(BarChart::bar_text(8.0, 8.0, 2), "██");
        assert_eq!(BarChart::bar_text(1.0, 16.0, 2), "▏");
        assert_eq!(BarChart::bar_text(3.0, 16.0, 1), "▎");
    }
}
