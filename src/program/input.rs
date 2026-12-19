//! Получение событий: очередь, EventProxy, терминал, таймеры, мышь.

use super::*;

impl Program {
    /// Получить следующее событие (`getEvent`): сначала очередь, потом терминал.
    pub fn get_event(&mut self) -> Event {
        let ev = self.next_event();
        // Наблюдатель событий (окно Event Viewer в tvdemo).
        if !ev.is_nothing() {
            if let Some(id) = self.event_monitor {
                match self.group.view_mut(id) {
                    Some(v) => v.monitor_event(&ev),
                    None => self.event_monitor = None,
                }
            }
        }
        ev
    }

    pub(super) fn next_event(&mut self) -> Event {
        self.fire_timers();
        if !self.toasts.is_empty() {
            self.expire_toasts();
        }
        if let Some(e) = self.ctx.queue.pop_front() {
            return e;
        }
        if self.proxy_streak < 32 {
            if let Ok(e) = self.proxy_events.try_recv() {
                self.proxy_streak += 1;
                return e;
            }
        }
        // Пока кнопка мыши нажата — короткий тайм-аут для автоповтора.
        let mut timeout = if self.mouse_buttons != 0 { Duration::from_millis(60) } else { Duration::from_millis(100) };
        // Не ждём ввода дольше, чем до ближайшего таймера.
        if let Some(t) = self.ctx.next_timer_in() {
            timeout = timeout.min(t);
        }
        // Поток сообщений не должен мешать клавиатуре, мыши и выходу.
        if self.proxy_streak >= 32 {
            timeout = Duration::ZERO;
        }
        self.proxy_streak = 0;
        match self.backend.read(timeout) {
            Some(RawEvent::Key(k)) => Event::KeyDown(k),
            Some(RawEvent::Paste(text)) => Event::Paste(text),
            Some(RawEvent::Mouse { pos, buttons, mods, wheel }) => self.convert_mouse(pos, buttons, mods, wheel),
            Some(RawEvent::Resize(s)) => {
                self.resize(s);
                Event::Nothing
            }
            Some(RawEvent::Command(c)) => Event::Command(Message::new(c)),
            None => {
                if let Ok(e) = self.proxy_events.try_recv() {
                    self.proxy_streak = 1;
                    return e;
                }
                if self.mouse_buttons != 0 {
                    Event::MouseAuto(self.last_mouse)
                } else {
                    Event::Nothing
                }
            }
        }
    }

    /// Доставляет `cm::TIMER` представлениям, чьи таймеры подошли.
    pub(super) fn fire_timers(&mut self) {
        if self.ctx.timers.is_empty() {
            return;
        }
        let now = Instant::now();
        let mut due = Vec::new();
        self.ctx.timers.retain_mut(|t| {
            if t.deadline > now {
                return true;
            }
            due.push((t.id, t.view));
            match t.period {
                Some(p) => {
                    // Пропущенные срабатывания не копятся.
                    t.deadline += p;
                    if t.deadline <= now {
                        t.deadline = now + p;
                    }
                    true
                }
                None => false,
            }
        });
        for (tid, vid) in due {
            self.request_redraw();
            self.ctx.depth = 0;
            self.ctx.owner_sizes.clear();
            let found = self.group.call_on(vid, &mut self.ctx, &mut |v, ctx| {
                let mut ev = Event::Broadcast(Message::with(cm::TIMER, Info::Int(tid.0 as i64)));
                v.handle_event(&mut ev, ctx);
            });
            if !found {
                self.ctx.timers.retain(|t| t.view != vid);
            }
            self.ctx.outbox.clear();
            self.ctx.depth = 0;
            self.process_requests();
        }
    }

    /// Сдвигает часы таймеров на `by` вперёд: сработают все, чей срок
    /// наступит за это время. Для тестов с `HeadlessBackend`, чтобы не
    /// ждать по-настоящему; после вызова сделайте `pump`.
    pub fn advance_timers(&mut self, by: Duration) {
        for t in &mut self.ctx.timers {
            t.deadline = t.deadline.checked_sub(by).unwrap_or_else(Instant::now);
        }
    }

    /// Превращает состояние мыши в событие нажатия/отпускания/движения.
    pub(super) fn convert_mouse(&mut self, pos: Point, mut buttons: u8, mods: crate::event::Mods, wheel: i8) -> Event {
        if self.reverse_buttons {
            // Левая ↔ правая (биты 0 и 1).
            buttons = (buttons & !3) | ((buttons & 1) << 1) | ((buttons & 2) >> 1);
        }
        let old = self.mouse_buttons;
        let mut me = MouseEvent { pos, buttons, double: false, mods, wheel };
        let ev = if wheel != 0 {
            Event::MouseWheel(me)
        } else if buttons & !old != 0 {
            let now = Instant::now();
            if let Some((t, p)) = self.last_click {
                me.double = p == pos && now.duration_since(t) < self.double_delay;
            }
            self.last_click = if me.double { None } else { Some((now, pos)) };
            Event::MouseDown(me)
        } else if old & !buttons != 0 {
            me.buttons = old & !buttons;
            Event::MouseUp(me)
        } else if pos != self.last_mouse.pos {
            Event::MouseMove(me)
        } else {
            Event::Nothing
        };
        if wheel == 0 {
            self.mouse_buttons = buttons;
        }
        self.last_mouse = MouseEvent { buttons, wheel: 0, double: false, ..me };
        ev
    }

    /// Изменение размера терминала.
    pub(super) fn resize(&mut self, s: Point) {
        self.request_redraw();
        self.screen = ScreenBuffer::new(s.x.max(1) as usize, s.y.max(1) as usize);
        self.ctx.screen_size = s;
        self.group.change_bounds(Rect::new(0, 0, s.x, s.y));
        self.menu = None;
    }
}
