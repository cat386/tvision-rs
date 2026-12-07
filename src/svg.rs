//! Снимок экрана в SVG: [`ScreenBuffer::to_svg`] и [`ScreenBuffer::crop`].
//!
//! Нужен для документации: картинка в цвете, с точными рамками, и её можно
//! пересоздать из кода после любой правки интерфейса (см.
//! [`crate::platform::ScriptBackend`]). Цвета BIOS рисуются палитрой VGA
//! ([`crate::color::VGA_RGB`]), цвета xterm — по своим номерам.
//!
//! Символы рамок (`═║╔╟┼…`) и блоки (`█▀▄▌▐░▒▓`) рисуются линиями и
//! прямоугольниками, а не буквами шрифта: так линии соседних строк
//! смыкаются без зазоров при любом шрифте.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::boxdraw::joints;
use crate::color::{bg_rgb, fg_rgb, VGA_RGB};
use crate::drawbuf::ScreenBuffer;
use crate::geometry::Rect;

/// Ширина клетки в единицах SVG.
const CW: f32 = 9.0;
/// Высота клетки в единицах SVG.
const CH: f32 = 18.0;
/// Расстояние между линиями двойной рамки от середины клетки.
const D: f32 = 2.0;
/// Шрифт для букв (рамки рисуются отдельно).
const FONT: &str = "'DejaVu Sans Mono', Consolas, 'Cascadia Mono', 'Liberation Mono', monospace";

fn hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFF_FFFF)
}

fn esc(c: char, out: &mut String) {
    match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        c => out.push(c),
    }
}

/// Линии символа рамки в клетке `(x, y)` → команды пути SVG.
fn box_path(j: [u8; 4], x: f32, y: f32, out: &mut String) {
    let (cx, cy) = (x + CW / 2.0, y + CH / 2.0);
    let [up, down, left, right] = j;
    let mut seg = |x1: f32, y1: f32, x2: f32, y2: f32| {
        let _ = write!(out, "M{x1} {y1}L{x2} {y2}");
    };
    // Одинарные: от середины к краю (у двойной поперечной — от её дальней линии).
    let dv = if up == 2 || down == 2 { D } else { 0.0 };
    let dh = if left == 2 || right == 2 { D } else { 0.0 };
    if up == 1 {
        seg(cx, y, cx, cy + dh);
    }
    if down == 1 {
        seg(cx, cy - dh, cx, y + CH);
    }
    if left == 1 {
        seg(x, cy, cx + dv, cy);
    }
    if right == 1 {
        seg(cx - dv, cy, x + CW, cy);
    }
    // Двойные: две параллельные линии; во внутреннем углу линия
    // останавливается на поперечной, снаружи — продолжается.
    if up == 2 {
        let l_end = if left > 0 { cy - D } else { cy + D };
        let r_end = if right > 0 { cy - D } else { cy + D };
        seg(cx - D, y, cx - D, l_end);
        seg(cx + D, y, cx + D, r_end);
    }
    if down == 2 {
        let l_start = if left > 0 { cy + D } else { cy - D };
        let r_start = if right > 0 { cy + D } else { cy - D };
        seg(cx - D, l_start, cx - D, y + CH);
        seg(cx + D, r_start, cx + D, y + CH);
    }
    if left == 2 {
        let t_end = if up > 0 { cx - D } else { cx + D };
        let b_end = if down > 0 { cx - D } else { cx + D };
        seg(x, cy - D, t_end, cy - D);
        seg(x, cy + D, b_end, cy + D);
    }
    if right == 2 {
        let t_start = if up > 0 { cx + D } else { cx - D };
        let b_start = if down > 0 { cx + D } else { cx - D };
        seg(t_start, cy - D, x + CW, cy - D);
        seg(b_start, cy + D, x + CW, cy + D);
    }
}

/// Блок (`█▀▄▌▐░▒▓`): прямоугольник `(dx, dy, w, h)` в долях клетки и непрозрачность.
fn block(c: char) -> Option<(f32, f32, f32, f32, f32)> {
    Some(match c {
        '█' => (0.0, 0.0, 1.0, 1.0, 1.0),
        '▀' => (0.0, 0.0, 1.0, 0.5, 1.0),
        '▄' => (0.0, 0.5, 1.0, 0.5, 1.0),
        '▌' => (0.0, 0.0, 0.5, 1.0, 1.0),
        '▐' => (0.5, 0.0, 0.5, 1.0, 1.0),
        '░' => (0.0, 0.0, 1.0, 1.0, 0.25),
        '▒' => (0.0, 0.0, 1.0, 1.0, 0.5),
        '▓' => (0.0, 0.0, 1.0, 1.0, 0.75),
        // Нижние восьмые ▁▂▃▅▆▇ и левые ▉▊▋▍▎▏ (графики, полосы).
        '\u{2581}'..='\u{2587}' => {
            let h = (c as u32 - 0x2580) as f32 / 8.0;
            (0.0, 1.0 - h, 1.0, h, 1.0)
        }
        '\u{2589}'..='\u{258F}' => (0.0, 0.0, (0x2590 - c as u32) as f32 / 8.0, 1.0, 1.0),
        _ => return None,
    })
}

impl ScreenBuffer {
    /// Часть экрана: прямоугольник `r` (обрезается по краям экрана).
    pub fn crop(&self, r: Rect) -> ScreenBuffer {
        let x0 = r.a.x.clamp(0, self.width as i32) as usize;
        let y0 = r.a.y.clamp(0, self.height as i32) as usize;
        let x1 = r.b.x.clamp(x0 as i32, self.width as i32) as usize;
        let y1 = r.b.y.clamp(y0 as i32, self.height as i32) as usize;
        let mut out = ScreenBuffer::new(x1 - x0, y1 - y0);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = self.get(x, y);
                *out.get_mut(x - x0, y - y0) =
                    if (x == x0 && c.is_wide_tail()) || (x + 1 == x1 && c.width() == 2) { crate::Cell::new(' ', c.attr) } else { c };
            }
        }
        out
    }

    /// Экран как картинка SVG: клетка 9×18 единиц, цвета BIOS — палитрой
    /// VGA. Рамки и блоки — векторные, буквы — моноширинным шрифтом.
    ///
    /// ```
    /// use tvision::*;
    /// let mut s = ScreenBuffer::new(3, 1);
    /// *s.get_mut(0, 0) = Cell::new('╔', 0x1F);
    /// *s.get_mut(1, 0) = Cell::new('A', 0x1F);
    /// let svg = s.to_svg();
    /// assert!(svg.starts_with("<svg") && svg.contains(">A</text>"));
    /// ```
    pub fn to_svg(&self) -> String {
        let (w, h) = (self.width as f32 * CW, self.height as f32 * CH);
        let mut out = String::new();
        let _ = writeln!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" \
             font-family=\"{FONT}\" font-size=\"15\">"
        );
        let fg = |a| hex(fg_rgb(a, &VGA_RGB));
        let bg = |a| hex(bg_rgb(a, &VGA_RGB));

        // Фон: подряд идущие клетки одного цвета — один прямоугольник.
        out.push_str("<g shape-rendering=\"crispEdges\">\n");
        for y in 0..self.height {
            let mut x = 0;
            while x < self.width {
                let color = bg(self.get(x, y).attr);
                let mut x2 = x + 1;
                while x2 < self.width && bg(self.get(x2, y).attr) == color {
                    x2 += 1;
                }
                let _ = writeln!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{CH}\" fill=\"{color}\"/>",
                    x as f32 * CW,
                    y as f32 * CH,
                    (x2 - x) as f32 * CW
                );
                x = x2;
            }
        }
        out.push_str("</g>\n");

        // Рамки и блоки — по цвету: (цвет, непрозрачность) → фигуры.
        let mut paths: BTreeMap<String, String> = BTreeMap::new();
        let mut blocks: BTreeMap<(String, u8), String> = BTreeMap::new();
        for y in 0..self.height {
            let py = y as f32 * CH;
            let mut x = 0;
            while x < self.width {
                let c = self.get(x, y);
                let px = x as f32 * CW;
                if let Some(j) = joints(c.ch).filter(|_| c.grapheme.is_none()) {
                    box_path(j, px, py, paths.entry(fg(c.attr)).or_default());
                    x += 1;
                } else if let Some((dx, dy, bw, bh, op)) = block(c.ch).filter(|_| c.grapheme.is_none()) {
                    // Одинаковые блоки подряд (фон рабочего стола, полосы) —
                    // один прямоугольник; у половинок по ширине — нет.
                    let mut n = 1;
                    if bw == 1.0 {
                        while x + n < self.width && self.get(x + n, y).ch == c.ch && fg(self.get(x + n, y).attr) == fg(c.attr) {
                            n += 1;
                        }
                    }
                    let _ = write!(
                        blocks.entry((fg(c.attr), (op * 100.0) as u8)).or_default(),
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                        px + dx * CW,
                        py + dy * CH,
                        bw * CW * n as f32,
                        bh * CH
                    );
                    x += n;
                } else {
                    x += 1;
                }
            }
        }
        for ((color, op), rects) in &blocks {
            let opacity = if *op >= 100 { String::new() } else { format!(" fill-opacity=\"{}\"", *op as f32 / 100.0) };
            let _ = writeln!(out, "<g shape-rendering=\"crispEdges\" fill=\"{color}\"{opacity}>{rects}</g>");
        }
        for (color, d) in &paths {
            let _ = writeln!(out, "<path d=\"{d}\" stroke=\"{color}\" stroke-width=\"1.2\" fill=\"none\" stroke-linecap=\"square\"/>");
        }

        // Буквы: подряд идущие символы одного цвета — один <text>, у каждого
        // символа своё x (середина клетки), чтобы буквы стояли по клеткам.
        for y in 0..self.height {
            let mut x = 0;
            while x < self.width {
                let color = fg(self.get(x, y).attr);
                let styles = self.get(x, y).attr & crate::color::TEXT_STYLES;
                let mut decoration = String::new();
                if styles & crate::color::UNDERLINE != 0 {
                    decoration.push_str(" text-decoration=\"underline\"");
                }
                if styles & crate::color::BOLD != 0 {
                    decoration.push_str(" font-weight=\"bold\"");
                }
                if styles & crate::color::ITALIC != 0 {
                    decoration.push_str(" font-style=\"italic\"");
                }
                let (mut xs, mut text) = (String::new(), String::new());
                let mut x2 = x;
                while x2 < self.width && fg(self.get(x2, y).attr) == color && self.get(x2, y).attr & crate::color::TEXT_STYLES == styles {
                    let c = self.get(x2, y);
                    let wide = x2 + 1 < self.width && self.get(x2 + 1, y).is_wide_tail();
                    if let Some(g) = &c.grapheme {
                        let cx = x2 as f32 * CW + if wide { CW } else { CW / 2.0 };
                        let mut cluster = String::new();
                        for ch in g.chars() {
                            esc(ch, &mut cluster);
                        }
                        let _ = writeln!(
                            out,
                            "<text y=\"{}\" x=\"{cx}\" fill=\"{color}\" text-anchor=\"middle\" xml:space=\"preserve\"{decoration}>{cluster}</text>",
                            y as f32 * CH + 13.5
                        );
                    } else if c.ch != ' ' && !c.is_wide_tail() && joints(c.ch).is_none() && block(c.ch).is_none() {
                        let cx = x2 as f32 * CW + if wide { CW } else { CW / 2.0 };
                        if !xs.is_empty() {
                            xs.push(' ');
                        }
                        let _ = write!(xs, "{cx}");
                        esc(c.ch, &mut text);
                    }
                    x2 += 1;
                }
                if !text.is_empty() {
                    let _ = writeln!(
                        out,
                        "<text y=\"{}\" x=\"{xs}\" fill=\"{color}\" text-anchor=\"middle\" xml:space=\"preserve\"{decoration}>{text}</text>",
                        y as f32 * CH + 13.5
                    );
                }
                x = x2;
            }
        }
        out.push_str("</svg>\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawbuf::Cell;
    use crate::geometry::Point;

    fn screen(rows: &[&str], attr: crate::Attr) -> ScreenBuffer {
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        let mut s = ScreenBuffer::new(w, rows.len());
        for (y, r) in rows.iter().enumerate() {
            for (x, ch) in r.chars().enumerate() {
                *s.get_mut(x, y) = Cell::new(ch, attr);
            }
        }
        s
    }

    #[test]
    fn colors_text_and_frames() {
        let s = screen(&["╔═╗", "║<║", "╚═╝"], 0x1E); // жёлтый на синем
        let svg = s.to_svg();
        assert!(svg.contains("viewBox=\"0 0 27 54\""));
        assert!(svg.contains("fill=\"#0000aa\""), "фон — синий VGA");
        assert!(svg.contains("stroke=\"#ffff55\""), "рамка — линиями цвета текста");
        assert!(svg.contains(">&lt;</text>"), "буквы экранируются");
        assert!(!svg.contains(">╔"), "символы рамок не пишутся буквами");
        // Фон строки одного цвета — один прямоугольник.
        assert_eq!(svg.matches("<rect x=\"0\" y=\"0\" width=\"27\"").count(), 1);
    }

    #[test]
    fn blocks_and_wide_chars() {
        let mut s = screen(&["░█日 "], 0x70);
        s.get_mut(3, 0).ch = '\0'; // хвост широкого символа
        let svg = s.to_svg();
        assert!(svg.contains("fill-opacity=\"0.25\""));
        assert!(svg.contains("x=\"27\"") && svg.contains(">日</text>"), "широкий символ — по середине двух клеток");
    }

    #[test]
    fn crop_takes_part_of_screen() {
        let s = screen(&["abcd", "efgh", "ijkl"], 0x07);
        let c = s.crop(Rect::new(1, 1, 3, 9));
        assert_eq!((c.width, c.height), (2, 2));
        assert_eq!(c.to_text(), "fg\njk");
        assert_eq!(s.crop(Rect { a: Point::new(5, 0), b: Point::new(9, 1) }).width, 0);
    }
}
