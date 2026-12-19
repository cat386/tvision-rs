//! Обработка событий: доставка, модальный режим, запросы представлений, меню.

use super::*;

impl Program {
    /// Обработать событие (`TProgram::handleEvent` + доставка).
    pub fn handle(&mut self, mut ev: Event, handler: Option<&mut dyn AppHandler>) {
        let mut handler = handler;
        if ev.is_nothing() {
            self.after_event(&ev);
            if let Some(h) = handler.as_deref_mut() {
                h.idle(self);
            }
            return;
        }

        self.request_redraw();
        match &ev {
            Event::MouseMove(m) => self.hover = Some((m.pos, Instant::now())),
            Event::MouseAuto(_) => {}
            _ => self.hover = None,
        }
        // Щелчок по уведомлению закрывает его и дальше не идёт.
        if let Event::MouseDown(m) = &ev {
            let hit = self.toast_rects().iter().position(|r| r.is_some_and(|r| r.contains(m.pos)));
            if let Some(i) = hit {
                self.toasts.remove(i);
                self.after_event(&Event::Nothing);
                return;
            }
        }

        // Открытое меню перехватывает ввод и команды; фоновые Broadcast
        // продолжают обновлять представления рабочего стола.
        if self.menu.is_some() && !matches!(ev, Event::Broadcast(_)) {
            self.handle_menu(&ev);
            self.after_event(&ev);
            return;
        }

        if let Some(modal) = self.modal_stack.last().copied().filter(|_| !matches!(ev, Event::Broadcast(_))) {
            self.handle_modal(modal, &mut ev);
            if !ev.is_nothing() && !ev.is_mouse() {
                if let Some(mut h) = self.modal_hook.take() {
                    h(self, &mut ev);
                    if self.modal_hook.is_none() {
                        self.modal_hook = Some(h);
                    }
                }
            }
        } else {
            // Alt+1..9 — выбор окна по номеру.
            if let Some(k) = ev.key() {
                if let Some(c) = k.alt_char() {
                    if let Some(d) = c.to_digit(10) {
                        if d >= 1 {
                            let di = self.desktop_index();
                            let mut b = Event::Broadcast(Message::with(cm::SELECT_WINDOW_NUM, Info::Int(d as i64)));
                            self.ctx.depth = 0;
                            self.group.dispatch(di, &mut b, &mut self.ctx);
                            ev.clear();
                        }
                    }
                }
            }
            self.ctx.depth = 0;
            self.ctx.owner_sizes.clear();
            self.group.handle_group_event(&mut ev, &mut self.ctx);

            if ev.command() == Some(cm::QUIT) {
                if self.group.valid(cm::QUIT, &mut self.ctx) {
                    self.running = false;
                }
                self.ctx.outbox.clear();
                ev.clear();
            }
            if !ev.is_nothing() {
                if let Some(h) = handler {
                    h.handle_event(self, &mut ev);
                }
            }
            // Палитра команд: если обработчик приложения не открыл свою,
            // открываем стандартную и выполняем выбранную команду.
            if ev.command() == Some(cm::COMMAND_PALETTE) {
                ev.clear();
                if let Some(c) = crate::widgets::CommandPalette::open(self) {
                    self.put_event(Event::command_event(c));
                }
            }
        }
        self.after_event(&ev);
    }

    /// Доставка события в модальном режиме: строка состояния + модальное представление.
    pub(super) fn handle_modal(&mut self, modal: ViewId, ev: &mut Event) {
        self.ctx.depth = 0;
        self.ctx.owner_sizes.clear();
        // Строка состояния видит клавиши первой и принимает щелчки по себе.
        if let Some(sl) = self.status_line_id.and_then(|id| self.group.index_of(id)) {
            let sl_bounds = self.group.children[sl].vs().bounds();
            let to_status = if matches!(ev, Event::KeyDown(_)) {
                true
            } else if ev.is_mouse() {
                match self.ctx.mouse_grab {
                    Some(g) => self.group.children[sl].contains_id(g),
                    None => ev.mouse().map(|m| sl_bounds.contains(m.pos)).unwrap_or(false),
                }
            } else {
                false
            };
            if to_status {
                self.ctx.phase = Phase::PreProcess;
                self.group.dispatch(sl, ev, &mut self.ctx);
                self.ctx.phase = Phase::Focused;
                if ev.is_mouse() {
                    ev.clear();
                }
            }
        }
        if ev.is_nothing() {
            return;
        }
        let di = self.desktop_index();
        let screen = self.ctx.screen_size;
        let desk_origin = self.group.children[di].vs().origin;
        let desk_size = self.group.children[di].vs().size;
        let desk = desk_of(&mut self.group, di);
        let mi = match desk.index_of(modal) {
            Some(i) => i,
            None => return,
        };
        if let Some(m) = ev.mouse_mut() {
            m.pos -= desk_origin;
        }
        // Щелчки вне модального окна игнорируются (если мышь никто не захватил).
        if ev.is_mouse() && self.ctx.mouse_grab.is_none() {
            let inside = ev.mouse().map(|m| desk.children[mi].vs().bounds().contains(m.pos)).unwrap_or(false);
            if !inside {
                return;
            }
        }
        self.ctx.depth = 1;
        self.ctx.owner_sizes = vec![screen];
        let _ = desk_size;
        desk.dispatch(mi, ev, &mut self.ctx);
        self.ctx.depth = 0;
        self.ctx.owner_sizes.clear();
    }

    /// Работа после каждого события: запросы, смена команд, снятие захвата мыши.
    pub(super) fn after_event(&mut self, ev: &Event) {
        // Сообщения, адресованные «владельцу программы», некому получать.
        self.ctx.outbox.clear();
        self.ctx.depth = 0;
        if matches!(ev, Event::MouseUp(_)) && self.mouse_buttons == 0 {
            self.ctx.release_mouse();
        }
        self.process_requests();
        self.update_window_commands();
        self.update_view_commands();
        if self.ctx.commands_changed {
            self.request_redraw();
            self.ctx.commands_changed = false;
            let mut b = Event::Broadcast(Message::new(cm::COMMAND_SET_CHANGED));
            self.ctx.depth = 0;
            self.group.broadcast_children(&mut b, &mut self.ctx);
            self.ctx.outbox.clear();
        }
    }

    /// Выполняет запросы представлений к программе. Запросы, появившиеся
    /// во время выполнения других (например, вопрос после закрытия диалога),
    /// выполняются тут же, а не после следующего события.
    pub(super) fn process_requests(&mut self) {
        loop {
            let reqs = std::mem::take(&mut self.ctx.requests);
            if reqs.is_empty() {
                break;
            }
            for r in reqs {
                match r {
                    Request::MenuBar { item, mouse } => self.open_menu_bar(item, mouse),
                    Request::Popup { menu, pos } => {
                        self.menu = Some(MenuSession::popup(menu, pos, self.ctx.screen_size));
                    }
                    Request::Exec { view, reply_to, tag, anchor, place } => self.exec_request(view, reply_to, tag, anchor, place),
                    Request::WithProgram(f) => f(self),
                    Request::Focus(id) => {
                        self.ctx.depth = 0;
                        self.group.focus_path(id, &mut self.ctx);
                        self.ctx.outbox.clear();
                    }
                }
            }
        }
    }

    /// Выполняет запрос `Ctx::exec`: модальный запуск и доставка результата.
    pub(super) fn exec_request(
        &mut self,
        mut view: Box<dyn View>,
        reply_to: Option<ViewId>,
        tag: u16,
        anchor: Option<ViewId>,
        place: Option<crate::view::PlaceFn>,
    ) {
        // Размещение относительно якоря.
        if let (Some(a), Some(f)) = (anchor, place) {
            if let Some((b, owner)) = self.group.geometry_of(a) {
                let nb = f(b, owner);
                // `change_bounds`, чтобы дети окна подстроились под новый размер.
                view.change_bounds(nb);
            }
        }
        // Перевод координат: от владельца `anchor` к рабочему столу.
        if let Some(a) = anchor {
            if let Some(o) = self.group.owner_origin_of(a) {
                let desk_origin = self.group.children[self.desktop_index()].vs().origin;
                let shift = o - desk_origin;
                let b = view.vs().bounds().moved(shift.x, shift.y);
                view.vs_mut().set_bounds(b);
            }
        }
        let (cmd, v) = self.exec_view(view);
        if let Some(id) = reply_to {
            self.ctx.depth = 0;
            self.ctx.owner_sizes.clear();
            let mut slot = Some(v);
            self.group.call_on(id, &mut self.ctx, &mut |target, ctx| {
                if let Some(v) = slot.take() {
                    target.exec_result(tag, cmd, v, ctx);
                }
            });
            self.ctx.outbox.clear();
        }
    }

    /// Даёт представлениям обновить свои команды: сначала тем, что вне фокуса,
    /// затем тем, что в фокусе (`updateCommands` в C++).
    pub(super) fn update_view_commands(&mut self) {
        let ctx = &mut self.ctx;
        self.group.for_each_view(&mut |v| {
            if !v.vs().is_focused() {
                v.update_commands(ctx);
            }
        });
        self.group.for_each_view(&mut |v| {
            if v.vs().is_focused() {
                v.update_commands(ctx);
            }
        });
    }

    /// Разрешает команды окна в зависимости от активного окна
    /// (то, что в C++ делал `TWindow::setState(sfSelected)`).
    pub(super) fn update_window_commands(&mut self) {
        let flags = {
            let desk = self.desktop();
            desk.group.current_view().and_then(|v| v.as_window()).map(|w| w.flags)
        };
        let has = flags.is_some();
        let f = flags.unwrap_or(0);
        self.ctx.set_command(cm::NEXT, has);
        self.ctx.set_command(cm::PREV, has);
        self.ctx.set_command(cm::CLOSE, f & wf::CLOSE != 0);
        self.ctx.set_command(cm::ZOOM, f & wf::ZOOM != 0);
        self.ctx.set_command(cm::RESIZE, f & (wf::MOVE | wf::GROW) != 0);
    }

    /// Открывает сеанс меню из строки меню.
    pub(super) fn open_menu_bar(&mut self, item: Option<usize>, _mouse: bool) {
        let id = match self.menu_bar_id {
            Some(id) => id,
            None => return,
        };
        let (menu, origin) = match self.group.find::<MenuBar>(id) {
            Some(b) => (b.menu.clone(), b.vs.origin),
            None => return,
        };
        let (session, out) = MenuSession::from_bar(menu, origin, item, self.ctx.screen_size, &self.ctx.commands);
        self.menu = Some(session);
        self.apply_menu_outcome(out);
    }

    pub(super) fn handle_menu(&mut self, ev: &Event) {
        let out = match &mut self.menu {
            Some(s) => s.handle(ev, &self.ctx.commands),
            None => return,
        };
        self.apply_menu_outcome(out);
    }

    pub(super) fn apply_menu_outcome(&mut self, out: MenuOutcome) {
        match out {
            MenuOutcome::Continue => {}
            MenuOutcome::Closed => self.menu = None,
            MenuOutcome::Command(c) => {
                self.menu = None;
                self.ctx.put_event(crate::widgets::menu::command_event(c));
            }
        }
        if self.menu.is_none() {
            self.ctx.release_mouse();
        }
    }
}
