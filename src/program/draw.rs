//! Отрисовка экрана.

use super::*;

impl Program {
    /// Ограничить частоту полных кадров в простое. `None` — рисовать на каждом шаге.
    /// Периодический кадр подхватывает прямые изменения представлений без событий.
    /// Для немедленного обновления после фоновой правки используйте `request_redraw`.
    pub fn set_idle_redraw_interval(&mut self, interval: Option<Duration>) {
        self.idle_redraw_interval = interval;
        self.request_redraw();
    }

    /// Запланировать полный кадр на следующем шаге цикла.
    pub fn request_redraw(&mut self) {
        self.last_redraw = None;
    }

    pub(super) fn redraw_if_due(&mut self) {
        if let (Some(last), Some(interval)) = (self.last_redraw, self.idle_redraw_interval) {
            let tooltip_due = self
                .hover
                .is_some_and(|(_, since)| last.saturating_duration_since(since) < self.tooltip_delay && since.elapsed() >= self.tooltip_delay);
            if !tooltip_due && last.elapsed() < interval {
                return;
            }
        }
        self.redraw();
    }

    /// Перерисовать экран и вывести изменения в терминал.
    pub fn redraw(&mut self) {
        // Строке состояния — текущий контекст справки, строке меню — подсветку.
        let help = match &self.menu {
            Some(s) if s.help_ctx() != 0 => s.help_ctx(),
            _ => self.group.help_ctx(),
        };
        if let Some(sl) = self.status_line_mut() {
            sl.help_ctx = help;
        }
        let bar_sel = self.menu.as_ref().and_then(|s| s.bar_sel);
        if let Some(id) = self.menu_bar_id {
            if let Some(b) = self.group.find_mut::<MenuBar>(id) {
                b.active = bar_sel;
            }
        }

        {
            let mut dc = DrawCtx::new(&mut self.screen, &self.palette, &self.ctx.commands);
            self.group.draw_children(&mut dc);
            if let Some(s) = &self.menu {
                s.draw(&mut dc);
            }
        }
        // Уведомления и подсказка — поверх всего.
        let rects = if self.toasts.is_empty() { Vec::new() } else { self.toast_rects() };
        let tip = self.current_tooltip();
        {
            let mut dc = DrawCtx::new(&mut self.screen, &self.palette, &self.ctx.commands);
            for (t, r) in self.toasts.iter().zip(rects) {
                if let Some(r) = r {
                    t.draw(&mut dc, r);
                }
            }
            if let Some(t) = tip {
                t.draw(&mut dc, self.ctx.screen_size, self.tooltip_color);
            }
        }
        let size = self.ctx.screen_size;
        let cursor = if self.menu.is_some() { None } else { self.group.cursor_pos(Point::default(), Rect::new(0, 0, size.x, size.y)) };
        let (pos, ins) = match cursor {
            Some((p, i)) => (Some(p), i),
            None => (None, false),
        };
        self.backend.flush(&self.screen, pos, ins);
        self.last_redraw = Some(Instant::now());
    }
}
