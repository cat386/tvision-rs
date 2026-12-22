//! Отрисовка редактора и `impl View for Editor`.

use crate::drawbuf::DrawBuffer;
use crate::event::Event;
use crate::geometry::Rect;
use crate::text::{grapheme_ranges, grapheme_width_chars};
use crate::view::{Ctx, DrawCtx, View};

use super::buffer::{Editor, Pos};

impl Editor {
    /// Отрисовка (`TEditor::draw` / `drawLines`).
    pub(super) fn draw_editor(&self, dc: &mut DrawCtx) {
        let normal = dc.color(1);
        let selected = dc.color(2);
        let w = self.vs.size.x.max(0) as usize;
        let sel = self.selection();
        for row in 0..self.vs.size.y {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', normal, w);
            let li = (self.delta.y + row) as usize;
            if li < self.lines.len() {
                let line = &self.lines[li];
                let syntax = self.syntax_line(li);
                let mut x = 0usize;
                let dx = self.delta.x.max(0) as usize;
                // Цвет хвоста строки: выделение, переходящее на следующую строку.
                let in_sel = |col: usize| sel.map(|(a, b)| Pos::new(li, col) >= a && Pos::new(li, col) < b).unwrap_or(false);
                for range in grapheme_ranges(line) {
                    let ci = range.start;
                    let c = line[ci];
                    let cluster = &line[range];
                    let cw = if c == '\t' { self.tab_width - x % self.tab_width } else { grapheme_width_chars(cluster).max(1) };
                    // Видимая часть символа на экране: [x, x + cw) ∩ [dx, dx + w).
                    let vis_a = x.max(dx);
                    let vis_b = (x + cw).min(dx + w);
                    if vis_a < vis_b {
                        let attr = if in_sel(ci) {
                            selected
                        } else {
                            syntax.iter().find(|s| s.start <= ci && ci < s.end).map_or(normal, |s| self.syntax_colors.apply(normal, s.kind))
                        };
                        let attr = self.diagnostic_color(Pos::new(li, ci), attr, in_sel(ci));
                        if c == '\t' || vis_b - vis_a < cw {
                            // Табуляция или широкий символ, обрезанный краем, — пробелы.
                            b.move_char(vis_a - dx, ' ', attr, vis_b - vis_a);
                        } else {
                            let text: String = cluster.iter().collect();
                            b.move_str(x - dx, &text, attr);
                        }
                    }
                    x += cw;
                    if x >= dx + w {
                        break;
                    }
                }
                let eol = Pos::new(li, line.len());
                if self.diagnostic_at(eol).is_some() && x >= dx && x - dx < w {
                    b.move_char(x - dx, ' ', self.diagnostic_color(eol, normal, false), 1);
                }
                // Выделенный перевод строки показываем одной клеткой.
                if let Some((a, bnd)) = sel {
                    let eol = Pos::new(li, line.len());
                    if eol >= a && eol < bnd && x >= dx && x - dx < w {
                        b.move_char(x - dx, ' ', selected, 1);
                    }
                }
            }
            dc.write_line(0, row, self.vs.size.x, 1, &b);
        }
    }
}

impl View for Editor {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        self.draw_editor(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.palette
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.handle_editor_event(ev, ctx, false);
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        self.editor_exec_result(tag, command, view, ctx);
    }

    fn update_commands(&self, ctx: &mut Ctx) {
        self.editor_update_commands(ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.last_sync = None;
        self.update_cursor();
    }
}
