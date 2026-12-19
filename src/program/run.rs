//! Главный цикл и модальное выполнение окон (`execView`).

use super::*;

impl Program {
    /// Главный цикл программы (`TProgram::run`). Возвращается после `cm::QUIT`.
    pub fn run(&mut self, handler: &mut dyn AppHandler) {
        self.running = true;
        while self.running {
            self.step(handler);
        }
    }

    /// Одна итерация: отрисовка, получение события, обработка.
    /// Возвращает `false`, если событий не было.
    pub fn step(&mut self, handler: &mut dyn AppHandler) -> bool {
        self.redraw_if_due();
        let ev = self.get_event();
        let had = !ev.is_nothing();
        self.handle(ev, Some(handler));
        had
    }

    /// Обрабатывает все накопившиеся события (для тестов с `HeadlessBackend`).
    pub fn pump(&mut self, handler: &mut dyn AppHandler) {
        let mut idle = 0;
        while self.running && idle < 2 {
            if self.step(handler) {
                idle = 0;
            } else {
                idle += 1;
            }
        }
        self.redraw_if_due();
    }

    /// Модальное выполнение представления (`execView`).
    ///
    /// Представление вставляется на рабочий стол и получает все события, пока
    /// не вызовет `ctx.end_modal(cmd)` (диалоги делают это на OK/Cancel/Yes/No).
    /// Возвращает код завершения и само представление (чтобы прочитать данные).
    pub fn exec_view(&mut self, v: Box<dyn View>) -> (u16, Box<dyn View>) {
        self.exec_view_impl(v, None)
    }

    /// Модальное выполнение с фоновой работой. Функция `idle` вызывается,
    /// когда событий нет (примерно 10 раз в секунду, а также сразу после
    /// каждого события), и получает программу и id модального окна. Вернёт
    /// `Some(cmd)` — окно закроется с этим кодом.
    ///
    /// Так удобно двигать полосу выполнения в модальном диалоге:
    /// ```ignore
    /// let (cmd, dlg) = app.exec_dialog_idle(dlg, |app, _| {
    ///     let bar = app.find_mut::<ProgressBar>(bar_id)?;
    ///     bar.step(1);
    ///     if bar.is_done() { Some(cm::OK) } else { None }
    /// });
    /// ```
    pub fn exec_view_idle(&mut self, v: Box<dyn View>, idle: &mut dyn FnMut(&mut Program, ViewId) -> Option<u16>) -> (u16, Box<dyn View>) {
        self.exec_view_impl(v, Some(idle))
    }

    /// Как [`Program::exec_view_idle`], но с возвратом исходного типа.
    pub fn exec_dialog_idle<T: View>(&mut self, v: T, mut idle: impl FnMut(&mut Program, ViewId) -> Option<u16>) -> (u16, T) {
        let (cmd, b) = self.exec_view_idle(Box::new(v), &mut idle);
        let t = b.into_any().downcast::<T>().expect("тип представления");
        (cmd, *t)
    }

    pub(super) fn exec_view_impl(&mut self, mut v: Box<dyn View>, mut idle: Option<IdleFn<'_>>) -> (u16, Box<dyn View>) {
        let id = v.vs().id;
        v.set_state(sf::MODAL, true);
        let di = self.desktop_index();
        {
            let desk = desk_of(&mut self.group, di);
            desk.insert(v);
            self.ctx.depth = 1;
            desk.select_id(id, &mut self.ctx);
            self.ctx.depth = 0;
        }
        self.modal_stack.push(id);
        self.sync_view(id);
        self.ctx.end_state = None;

        let cmd = loop {
            if !self.running {
                break cm::CANCEL;
            }
            self.redraw();
            let ev = self.get_event();
            self.handle(ev, None);
            // Фоновая работа модального окна.
            if self.ctx.end_state.is_none() {
                if let Some(f) = idle.as_deref_mut() {
                    if let Some(c) = f(self, id) {
                        self.ctx.end_state = Some(c);
                    }
                    self.process_requests();
                }
            }
            if let Some(c) = self.ctx.end_state.take() {
                // Перед завершением спрашиваем `valid` (как `TGroup::execute`).
                // Через `call_on` — с той же глубиной, что при доставке
                // события, чтобы просьбы к владельцу (например, `ctx.select`
                // поля с ошибкой) дошли, а не пропали.
                self.ctx.depth = 0;
                self.ctx.owner_sizes.clear();
                let mut ok = true;
                self.group.call_on(id, &mut self.ctx, &mut |v, ctx| ok = v.valid(c, ctx));
                if ok {
                    break c;
                }
                // `valid` мог попросить показать сообщение или передать фокус.
                self.ctx.outbox.clear();
                self.process_requests();
            }
        };
        self.modal_stack.pop();
        let di = self.desktop_index();
        let desk = desk_of(&mut self.group, di);
        // Закрыть модальное представление можно только через `ctx.end_modal`
        // или `ctx.close` (см. `Group::process_outbox`); удалить его с рабочего
        // стола напрямую во время `exec_view` — ошибка в программе.
        let mut v = desk.remove(id).expect("модальное представление удалено с рабочего стола во время exec_view");
        v.set_state(sf::MODAL, false);
        self.ctx.release_mouse();
        self.request_redraw();
        (cmd, v)
    }

    /// Верхнее модальное представление (если сейчас идёт `exec_view`).
    pub fn modal_top(&self) -> Option<ViewId> {
        self.modal_stack.last().copied()
    }

    /// Модальное выполнение с возвратом исходного типа:
    /// `let (cmd, dlg) = app.exec_dialog(dlg);`
    pub fn exec_dialog<T: View>(&mut self, v: T) -> (u16, T) {
        let (cmd, b) = self.exec_view(Box::new(v));
        let t = b.into_any().downcast::<T>().expect("тип представления");
        (cmd, *t)
    }
}
