//! Символы псевдографики рамок и соединение линий.
//!
//! Часть ядра отрисовки: группа ([`crate::Group`]) рисует представления,
//! у которых [`crate::View::joins_lines`] истинно, после всех остальных и
//! соединяет их отрезки ([`crate::View::line_segment`]) между собой и с уже
//! нарисованными символами рамок (`╟───┼───╢`). Виджет [`crate::widgets::Line`]
//! — один из таких; ядро от него не зависит.

use std::collections::HashMap;

use crate::color::Attr;
use crate::geometry::Point;
use crate::view::DrawCtx;

// ----------------------------------------------------------------------
// Символы рамок
// ----------------------------------------------------------------------

/// Направления соединения в клетке: вверх, вниз, влево, вправо; 0 — нет,
/// 1 — одинарная, 2 — двойная.
pub type Joints = [u8; 4];

const UP: usize = 0;
const DOWN: usize = 1;
const LEFT: usize = 2;
const RIGHT: usize = 3;

/// Все символы рамок кодовой страницы 437 и их соединения.
const GLYPHS: [(char, Joints); 40] = [
    ('─', [0, 0, 1, 1]),
    ('│', [1, 1, 0, 0]),
    ('┌', [0, 1, 0, 1]),
    ('┐', [0, 1, 1, 0]),
    ('└', [1, 0, 0, 1]),
    ('┘', [1, 0, 1, 0]),
    ('├', [1, 1, 0, 1]),
    ('┤', [1, 1, 1, 0]),
    ('┬', [0, 1, 1, 1]),
    ('┴', [1, 0, 1, 1]),
    ('┼', [1, 1, 1, 1]),
    ('═', [0, 0, 2, 2]),
    ('║', [2, 2, 0, 0]),
    ('╔', [0, 2, 0, 2]),
    ('╗', [0, 2, 2, 0]),
    ('╚', [2, 0, 0, 2]),
    ('╝', [2, 0, 2, 0]),
    ('╠', [2, 2, 0, 2]),
    ('╣', [2, 2, 2, 0]),
    ('╦', [0, 2, 2, 2]),
    ('╩', [2, 0, 2, 2]),
    ('╬', [2, 2, 2, 2]),
    ('╒', [0, 1, 0, 2]),
    ('╓', [0, 2, 0, 1]),
    ('╕', [0, 1, 2, 0]),
    ('╖', [0, 2, 1, 0]),
    ('╘', [1, 0, 0, 2]),
    ('╙', [2, 0, 0, 1]),
    ('╛', [1, 0, 2, 0]),
    ('╜', [2, 0, 1, 0]),
    ('╞', [1, 1, 0, 2]),
    ('╟', [2, 2, 0, 1]),
    ('╡', [1, 1, 2, 0]),
    ('╢', [2, 2, 1, 0]),
    ('╤', [0, 1, 2, 2]),
    ('╥', [0, 2, 1, 1]),
    ('╧', [1, 0, 2, 2]),
    ('╨', [2, 0, 1, 1]),
    ('╪', [1, 1, 2, 2]),
    ('╫', [2, 2, 1, 1]),
];

/// Соединения символа рамки (`None` — не символ рамки).
pub fn joints(ch: char) -> Option<Joints> {
    GLYPHS.iter().find(|(c, _)| *c == ch).map(|(_, j)| *j)
}

/// Символ с ровно такими соединениями.
fn exact(j: Joints) -> Option<char> {
    GLYPHS.iter().find(|(_, g)| *g == j).map(|(c, _)| *c)
}

/// Обе стороны оси `(a, b)` — по более толстой, если `when` выполнено.
fn even_axis(j: &mut Joints, a: usize, b: usize, when: bool) {
    if when {
        let m = j[a].max(j[b]);
        j[a] = m;
        j[b] = m;
    }
}

/// Символ рамки для соединений. Сочетания, которых нет среди символов
/// (одинарная вверх и двойная вниз, конец линии с одной стороны),
/// заменяются ближайшими.
pub fn glyph(mut j: Joints) -> char {
    if let Some(c) = exact(j) {
        return c;
    }
    // Конец линии: черта продолжается в обе стороны своей оси.
    let (no_h, no_v) = (j[LEFT] == 0 && j[RIGHT] == 0, j[UP] == 0 && j[DOWN] == 0);
    even_axis(&mut j, UP, DOWN, no_h);
    even_axis(&mut j, LEFT, RIGHT, no_v);
    if j == [0; 4] {
        return ' ';
    }
    // Разные линии на одной оси — по более толстой.
    let (both_v, both_h) = (j[UP] != 0 && j[DOWN] != 0, j[LEFT] != 0 && j[RIGHT] != 0);
    even_axis(&mut j, UP, DOWN, both_v);
    even_axis(&mut j, LEFT, RIGHT, both_h);
    // Остались одиночные смешанные концы — всё одной толщины.
    exact(j).unwrap_or_else(|| {
        let m = j.iter().copied().max().unwrap_or(0);
        glyph(j.map(|v| if v == 0 { 0 } else { m }))
    })
}

fn merge(a: &mut Joints, b: Joints) {
    for i in 0..4 {
        a[i] = a[i].max(b[i]);
    }
}

// ----------------------------------------------------------------------
// Соединение линий в группе
// ----------------------------------------------------------------------

/// Отрезок линии для [`join_segments`]: клетки в координатах группы,
/// толщина и цвет.
pub struct Segment {
    pub start: Point,
    pub len: i32,
    pub vertical: bool,
    /// Толщина: 1 — одинарная, 2 — двойная.
    pub weight: u8,
    pub attr: Attr,
}

impl Segment {
    fn cell(&self, k: i32) -> (i32, i32) {
        if self.vertical {
            (self.start.x, self.start.y + k)
        } else {
            (self.start.x + k, self.start.y)
        }
    }

    /// Направления «назад» и «вперёд» вдоль линии.
    fn dirs(&self) -> (usize, usize) {
        if self.vertical {
            (UP, DOWN)
        } else {
            (LEFT, RIGHT)
        }
    }
}

/// Нарисовать линии с соединениями (координаты — в `dc`). Вызывается после
/// того, как нарисовано всё остальное: символы рамок, которые уже есть на
/// экране (рамка окна, линии вложенных групп), тоже соединяются.
///
/// * пересечение и общие клетки — объединение соединений (`┼`, `├`);
/// * конец линии вплотную к другой линии или к символу рамки поперёк —
///   соединение (`╟`, `┬`); вплотную к линии вдоль — продолжение;
/// * свободный конец — просто черта.
pub fn join_segments(dc: &mut DrawCtx, segs: &[Segment]) {
    // Соединения клеток линий и их цвета.
    let mut cells: HashMap<(i32, i32), (Joints, Attr)> = HashMap::new();
    // Клетки чужих символов рамок, которые надо дорисовать.
    let mut others: HashMap<(i32, i32), Joints> = HashMap::new();

    for s in segs {
        let w = s.weight;
        let (bk, fw) = s.dirs();
        for k in 0..s.len {
            let p = s.cell(k);
            let mut j = [0; 4];
            if k > 0 {
                j[bk] = w;
            }
            if k < s.len - 1 {
                j[fw] = w;
            }
            // Под линией уже символ рамки (линия поверх рамки) — соединить.
            let mut attr = s.attr;
            if let Some((g, a)) = dc.cell_at(p.0, p.1).and_then(|c| joints(c.ch).map(|g| (g, c.attr))) {
                merge(&mut j, g);
                attr = a;
            }
            let e = cells.entry(p).or_insert(([0; 4], attr));
            merge(&mut e.0, j);
            e.1 = attr;
        }
    }

    // Концы: что за ними. (Набор клеток линий здесь уже не меняется —
    // только их соединения.)
    for s in segs {
        let w = s.weight;
        let (bk, fw) = s.dirs();
        for (k, out, dir_out, dir_in) in [(0, -1, bk, fw), (s.len - 1, s.len, fw, bk)] {
            let beyond = s.cell(out);
            let joined = if let Some(e) = cells.get_mut(&beyond) {
                // Другая линия.
                e.0[dir_in] = e.0[dir_in].max(w);
                true
            } else {
                // Чужой символ рамки поперёк линии (рамка окна).
                let g = dc.cell_at(beyond.0, beyond.1).and_then(|c| joints(c.ch));
                let across = |g: &Joints| if s.vertical { g[LEFT] != 0 || g[RIGHT] != 0 } else { g[UP] != 0 || g[DOWN] != 0 };
                match g.filter(across) {
                    Some(g) => {
                        let e = others.entry(beyond).or_insert(g);
                        e[dir_in] = e[dir_in].max(w);
                        true
                    }
                    None => false,
                }
            };
            if joined {
                if let Some(e) = cells.get_mut(&s.cell(k)) {
                    e.0[dir_out] = e.0[dir_out].max(w);
                }
            }
        }
    }

    for ((x, y), j) in others {
        if let Some(c) = dc.cell_at(x, y) {
            dc.write_char(x, y, glyph(j), c.attr, 1);
        }
    }
    for ((x, y), (j, attr)) in cells {
        dc.write_char(x, y, glyph(j), attr, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_table() {
        for (c, j) in GLYPHS {
            assert_eq!(glyph(j), c);
            assert_eq!(joints(c), Some(j));
        }
        assert_eq!(glyph([0, 0, 0, 1]), '─', "свободный конец");
        assert_eq!(glyph([2, 1, 0, 0]), '║', "разная толщина на оси — по толстой");
        assert_eq!(glyph([2, 1, 0, 1]), '╟');
        assert_eq!(glyph([0, 0, 0, 0]), ' ');
    }
}
