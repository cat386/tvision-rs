//! `impl View for TreeView`: отрисовка и раздача событий.

use crate::drawbuf::DrawBuffer;
use crate::event::Event;
use crate::geometry::Rect;
use crate::text::char_width;
use crate::view::{default_handle_event, Ctx, DrawCtx, View};

use super::tree::TreeView;

impl View for TreeView {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let colors = self.palette_colors(dc);
        let w = self.vs.size.x.max(0) as usize;
        let focused = self.vs.is_focused();
        for y in 0..self.vs.size.y.max(0) as usize {
            let i = self.top + y;
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', colors.normal, w);
            if i < self.rows.len() {
                let is_cur = i == self.cursor;
                let node_color = self.node(self.path_of(&self.rows[i])).and_then(|n| n.color);
                let text_attr = match (is_cur, focused) {
                    (true, true) => colors.cursor,
                    (true, false) => colors.cursor_inactive,
                    _ => node_color.unwrap_or(colors.normal),
                };
                let segs = self.segments(i, text_attr, colors.lines);
                // Полоса курсора — от начала текста до правого края.
                if is_cur {
                    let pw = Self::prefix_width(&self.rows[i]).saturating_sub(self.left);
                    if pw < w {
                        b.move_char(pw, ' ', text_attr, w - pw);
                    }
                }
                // Горизонтальный сдвиг: пропускаем `left` ячеек.
                let mut skip = self.left;
                let mut x = 0;
                for (s, a) in segs {
                    let mut vis = String::new();
                    for c in s.chars() {
                        let cw = char_width(c);
                        if skip > 0 {
                            skip = skip.saturating_sub(cw);
                            continue;
                        }
                        vis.push(c);
                    }
                    if x < w {
                        x += b.move_str_limited(x, &vis, a, w - x);
                    }
                }
            }
            dc.write_line(0, y as i32, self.vs.size.x, 1, &b);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let focused = self.vs.is_focused();
        match ev {
            Event::MouseDown(m) => {
                self.on_mouse_down(*m, ctx);
                ev.clear();
            }
            Event::MouseWheel(m) => {
                self.on_wheel(m);
                ev.clear();
            }
            Event::KeyDown(k) if focused => {
                if self.on_key(*k, ctx) {
                    ev.clear();
                }
            }
            Event::Broadcast(m) => self.on_broadcast(m.command, &m.info, ctx),
            _ => {}
        }
        self.sync(ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.vs.set_bounds(bounds);
        self.left = self.left.min(self.max_left());
        self.ensure_visible();
    }
}
