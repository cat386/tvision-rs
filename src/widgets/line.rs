//! Линия: горизонтальная или вертикальная черта, одинарная или двойная.
//!
//! Линии соединяются сами: там, где они пересекаются, сходятся углом или
//! упираются друг в друга или в рамку окна, рисуется нужный символ —
//! `┼ ├ ┤ ┬ ┴ ┌ ┐ └ ┘`, двойные `╬ ╠ ╣ ╦ ╩ ╔ ╗ ╚ ╝` и смешанные
//! (`╟ ╢ ╤ ╧ ╪ ╫ ╒ ╓`…):
//!
//! ```text
//! ╔═════ Окно ═════╗
//! ║ Имя:  ...      ║
//! ╟───────┬────────╢    ← линия «до рамки» и вертикальная линия
//! ║ слева │ справа ║
//! ╚═══════╧════════╝
//! ```
//!
//! Соединяет линии группа, в которой они лежат (окно, диалог):
//! [`crate::group::Group::draw_children`] рисует линии последними и
//! смотрит, что уже нарисовано вокруг (рамка, другие линии). Отдельно от
//! группы линия рисуется простой чертой.

use crate::color::{palettes, Attr};
use crate::geometry::{Point, Rect};
use crate::layout::{Policy, SizePolicy};
use crate::view::{DrawCtx, View, ViewState};

/// Тип линии.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineStyle {
    #[default]
    Single,
    Double,
}

impl LineStyle {
    /// Вес для таблицы символов: 1 — одинарная, 2 — двойная.
    pub fn weight(self) -> u8 {
        match self {
            LineStyle::Single => 1,
            LineStyle::Double => 2,
        }
    }
}

/// Линия.
pub struct Line {
    pub vs: ViewState,
    /// Вертикальная (иначе горизонтальная).
    pub vertical: bool,
    pub style: LineStyle,
    /// Тянуть линию до рамки окна по всей ширине (высоте) группы, где бы
    /// она ни стояла, — например, в раскладке с отступами. Концы
    /// соединяются с рамкой (`╟───╢`).
    pub to_frame: bool,
}

impl Line {
    /// Линия в прямоугольнике: вертикальная, если он шириной в 1 клетку и
    /// выше, чем шире.
    pub fn new(bounds: Rect) -> Line {
        let vertical = bounds.width() == 1 && bounds.height() > 1;
        Line { vs: ViewState::new(bounds), vertical, style: LineStyle::Single, to_frame: false }
    }

    /// Горизонтальная линия.
    pub fn horizontal(bounds: Rect) -> Line {
        Line { vertical: false, ..Line::new(bounds) }
    }

    /// Вертикальная линия.
    pub fn vertical(bounds: Rect) -> Line {
        Line { vertical: true, ..Line::new(bounds) }
    }

    /// Двойная линия.
    pub fn double(mut self) -> Line {
        self.style = LineStyle::Double;
        self
    }

    /// До рамки окна (см. [`Line::to_frame`]).
    pub fn to_frame(mut self) -> Line {
        self.to_frame = true;
        self
    }
}

impl View for Line {
    crate::impl_view_basics!();

    /// Простая черта; соединения дорисовывает группа ([`crate::boxdraw`]).
    fn draw(&self, dc: &mut DrawCtx) {
        let attr = dc.color(1);
        let ch =
            glyph(if self.vertical { [self.style.weight(), self.style.weight(), 0, 0] } else { [0, 0, self.style.weight(), self.style.weight()] });
        dc.fill(self.vs.extent(), ch, attr);
    }

    fn palette(&self) -> &'static [u8] {
        palettes::LINE
    }

    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(1, 1))
    }

    /// Горизонтальная тянется по ширине, вертикальная — по высоте; толщина —
    /// одна клетка.
    fn size_policy(&self) -> SizePolicy {
        if self.vertical {
            SizePolicy::new(Policy::Fixed, Policy::Expanding)
        } else {
            SizePolicy::new(Policy::Expanding, Policy::Fixed)
        }
    }

    fn joins_lines(&self) -> bool {
        true
    }

    fn line_segment(&self, owner: &mut DrawCtx) -> Option<Segment> {
        let attr = owner.sub(self.vs.bounds(), self.palette()).color(1);
        segment_of(self, owner, attr)
    }
}

pub use crate::boxdraw::{glyph, joints, Joints, Segment};

/// Отрезок для линии `l`, лежащей в группе размером `size`, с учётом
/// «до рамки»: клетки `x = 0` и `x = size.x - 1` (рамка, если она
/// нарисована там символами рамки) пропускаются.
pub fn segment_of(l: &Line, dc: &DrawCtx, attr: Attr) -> Option<Segment> {
    let b = l.vs.bounds();
    if b.is_empty() {
        return None;
    }
    let (mut start, mut len) = (b.a, if l.vertical { b.height() } else { b.width() });
    if l.to_frame {
        let size = dc.size;
        let is_frame = |p: Point| dc.cell_at(p.x, p.y).and_then(|c| joints(c.ch)).is_some();
        if l.vertical {
            let top = if is_frame(Point::new(b.a.x, 0)) { 1 } else { 0 };
            let bottom = if is_frame(Point::new(b.a.x, size.y - 1)) { size.y - 2 } else { size.y - 1 };
            start = Point::new(b.a.x, top);
            len = bottom - top + 1;
        } else {
            let left = if is_frame(Point::new(0, b.a.y)) { 1 } else { 0 };
            let right = if is_frame(Point::new(size.x - 1, b.a.y)) { size.x - 2 } else { size.x - 1 };
            start = Point::new(left, b.a.y);
            len = right - left + 1;
        }
    }
    (len > 0).then_some(Segment { start, len, vertical: l.vertical, weight: l.style.weight(), attr })
}

/// Нарисовать линии с соединениями (см. [`crate::boxdraw::join_segments`]).
pub fn join_lines(dc: &mut DrawCtx, segs: &[Segment]) {
    crate::boxdraw::join_segments(dc, segs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::HeadlessBackend;
    use crate::widgets::{Dialog, Window};
    use crate::Program;

    /// Окно с линиями → текст его области на экране.
    fn render<V: View>(w: V) -> Vec<String> {
        let mut app = Program::new(Box::new(HeadlessBackend::new(40, 14)), None, None);
        let size = w.vs().size;
        app.insert_window(w);
        app.redraw();
        let sc = app.screen();
        (0..size.y).map(|y| (0..size.x).map(|x| sc.get(x as usize, y as usize).ch).collect()).collect()
    }

    #[test]
    fn joins_with_frame_and_each_other() {
        // 20 × 7, без заголовка и кнопок, чтобы рамка была видна целиком.
        let mut w = Window::new(Rect::new(0, 0, 20, 7), "", 0);
        w.flags = 0;
        w.add(Line::horizontal(Rect::new(1, 3, 19, 4)));
        w.add(Line::vertical(Rect::new(8, 1, 9, 6)));
        w.add(Line::vertical(Rect::new(13, 4, 14, 6)).double());
        let s = render(w);
        assert_eq!(
            s,
            vec![
                "╔═══════╤══════════╗",
                "║       │          ║",
                "║       │          ║",
                "╟───────┼────╥─────╢",
                "║       │    ║     ║",
                "║       │    ║     ║",
                "╚═══════╧════╩═════╝",
            ],
            "\n{}",
            s.join("\n")
        );
    }

    #[test]
    fn corners_and_free_ends() {
        let mut w = Window::new(Rect::new(0, 0, 20, 7), "", 0);
        w.flags = 0;
        // Угол из двух линий и свободная двойная линия.
        w.add(Line::horizontal(Rect::new(3, 2, 9, 3)));
        w.add(Line::vertical(Rect::new(9, 2, 10, 5)));
        w.add(Line::horizontal(Rect::new(12, 4, 16, 5)).double());
        let s = render(w);
        assert_eq!(s[2], "║  ──────┐         ║");
        assert_eq!(s[3], "║        │         ║");
        assert_eq!(s[4], "║        │  ════   ║");
    }

    #[test]
    fn to_frame_in_dialog_layout() {
        use crate::layout::VBox;
        let mut d = Dialog::new(Rect::new(0, 0, 24, 7), "");
        d.win.flags = 0;
        let a = d.add(crate::widgets::StaticText::new(Rect::default(), "верх"));
        let l = d.add(Line::horizontal(Rect::default()).to_frame());
        let b = d.add(crate::widgets::StaticText::new(Rect::default(), "низ"));
        d.set_layout(VBox::new().margins(3, 1, 3, 1).add(a).add(l).add(b));
        let s = render(d);
        // Рамка + отступ сверху: «верх» в строке 2, линия — в строке 3.
        let row = &s[3];
        let first = row.chars().next().unwrap();
        let last = row.chars().last().unwrap();
        assert!(matches!(first, '╟' | '├'), "{}", s.join("\n"));
        assert!(matches!(last, '╢' | '┤'), "{}", s.join("\n"));
        assert!(row.chars().skip(1).take(22).all(|c| c == '─'), "{}", s.join("\n"));
    }
}
