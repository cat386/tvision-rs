//! Уведомления (toast) и всплывающие подсказки.

use super::*;

impl Program {
    /// Показать всплывающее уведомление в правом нижнем углу рабочего
    /// стола на 4 секунды. Оно не забирает фокус и закрывается само (или
    /// щелчком мыши). Из представления — [`Ctx::notify`].
    ///
    /// ```no_run
    /// # use tvision::*;
    /// # fn f(app: &mut Program) {
    /// app.notify(ToastLevel::Success, "Сохранено", "Файл отчёт.txt записан");
    /// # }
    /// ```
    pub fn notify(&mut self, level: ToastLevel, title: &str, text: &str) {
        self.show_toast(Toast::new(level, title, text));
    }

    /// Показать готовое уведомление (своё время показа, цвет).
    pub fn show_toast(&mut self, t: Toast) {
        self.request_redraw();
        let mut t = t;
        t.shown = Instant::now();
        self.toasts.push(t);
        // Не больше восьми: самые старые уходят.
        if self.toasts.len() > 8 {
            self.toasts.remove(0);
        }
    }

    /// Уведомления на экране (от старых к новым).
    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    /// Убрать все уведомления.
    pub fn clear_toasts(&mut self) {
        if !self.toasts.is_empty() {
            self.request_redraw();
        }
        self.toasts.clear();
    }

    /// Прямоугольники уведомлений на экране.
    pub(super) fn toast_rects(&self) -> Vec<Option<Rect>> {
        let di = self.desktop_index();
        layout_toasts(&self.toasts, self.group.children[di].vs().bounds())
    }

    /// Убрать уведомления, время которых вышло.
    pub(super) fn expire_toasts(&mut self) {
        let now = Instant::now();
        let count = self.toasts.len();
        self.toasts.retain(|t| !t.expired(now));
        if self.toasts.len() != count {
            self.request_redraw();
        }
    }

    /// Подсказка для представления `id`: появляется, если задержать над ним
    /// мышь. Пустой текст убирает подсказку. Работает для любого
    /// представления, в том числе внутри диалогов.
    pub fn set_tooltip(&mut self, id: ViewId, text: &str) {
        self.request_redraw();
        if text.is_empty() {
            self.tooltips.remove(&id);
        } else {
            self.tooltips.insert(id, text.to_string());
        }
    }

    /// Подсказка, которая показана сейчас (если мышь задержали над
    /// представлением с подсказкой).
    pub fn current_tooltip(&self) -> Option<Tooltip> {
        let (at, since) = self.hover?;
        if self.menu.is_some() || self.mouse_buttons != 0 || since.elapsed() < self.tooltip_delay {
            return None;
        }
        // Над уведомлением подсказок нет.
        if self.toast_rects().iter().flatten().any(|r| r.contains(at)) {
            return None;
        }
        let text = tooltip_in(&self.group, at, &self.tooltips)?;
        Some(Tooltip { text, at })
    }
}

/// Подсказка под точкой `p` (координаты группы `g`): ищем самое глубокое
/// видимое представление под точкой, у которого есть подсказка, — сначала
/// заданная через `set_tooltip`, затем `View::tooltip_at`. Верхние
/// представления (в конце списка детей) проверяются первыми.
fn tooltip_in(g: &Group, p: Point, reg: &HashMap<ViewId, String>) -> Option<String> {
    for c in g.children.iter().rev() {
        let vs = c.vs();
        if !vs.is_visible() || !vs.bounds().contains(p) {
            continue;
        }
        let local = p - vs.origin;
        if let Some(inner) = c.as_group() {
            if let Some(t) = tooltip_in(inner, local, reg) {
                return Some(t);
            }
        }
        if let Some(t) = reg.get(&vs.id) {
            return Some(t.clone());
        }
        // Верхнее представление под точкой закрывает те, что под ним.
        return c.tooltip_at(local);
    }
    None
}
