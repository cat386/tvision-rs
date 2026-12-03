//! «Хлебные крошки» (`Breadcrumbs`): путь из сегментов, по которым можно
//! щёлкнуть, чтобы подняться на уровень выше.
//!
//! ```text
//!  C: › Users › makar › Документы
//! ```
//!
//! Подходит для файловых менеджеров, справки, вложенных настроек — везде,
//! где пользователь спускается вглубь и хочет быстро вернуться. Крошки
//! только сообщают о выборе: при щелчке по сегменту (или Enter на нём)
//! владельцу рассылается [`cm::BREADCRUMB_SELECTED`] с
//! `Info::Progress { id, value }` — id крошек и номер сегмента от нуля.
//! Что делать (перейти в каталог, обрезать путь), решает программа.
//!
//! Клавиатура (в фокусе): ← → / Home End — выбор сегмента, Enter или
//! пробел — перейти к нему. Если путь не помещается, начало сворачивается
//! в `…`, а последний сегмент виден всегда.

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Value, View, ViewState};

/// Палитра (индексы палитры диалога, как у строки ввода и меток):
/// 1 — сегменты, 2 — разделители, 3 — выбранный сегмент (в фокусе),
/// 4 — последний (текущий) сегмент.
pub const BREADCRUMBS_PALETTE: &[u8] = b"\x07\x06\x14\x08";

/// Хлебные крошки.
pub struct Breadcrumbs {
    pub vs: ViewState,
    segments: Vec<String>,
    /// Разделитель между сегментами.
    pub separator: String,
    /// Выбранный клавиатурой сегмент.
    cur: usize,
}

impl Breadcrumbs {
    /// Крошки из сегментов (высота — одна строка).
    pub fn new(bounds: Rect, segments: &[&str]) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        let segments: Vec<String> = segments.iter().map(|s| s.to_string()).collect();
        let cur = segments.len().saturating_sub(1);
        Breadcrumbs { vs, segments, separator: " › ".into(), cur }
    }

    /// Крошки из пути файловой системы: `"C:/Users/makar"` → `C: › Users › makar`.
    pub fn from_path(bounds: Rect, path: &str) -> Self {
        let mut b = Breadcrumbs::new(bounds, &[]);
        b.set_path(path);
        b
    }

    /// Свой разделитель (`" / "`, `" > "`).
    pub fn with_separator(mut self, sep: &str) -> Self {
        self.separator = sep.into();
        self
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// Новый набор сегментов; выбран последний.
    pub fn set_segments(&mut self, segments: Vec<String>) {
        self.segments = segments;
        self.cur = self.segments.len().saturating_sub(1);
    }

    /// Сегменты из пути (разделители `/` и `\`; корень `/` сохраняется).
    pub fn set_path(&mut self, path: &str) {
        let mut segs: Vec<String> = Vec::new();
        if path.starts_with('/') {
            segs.push("/".into());
        }
        segs.extend(path.split(['/', '\\']).filter(|s| !s.is_empty()).map(String::from));
        self.set_segments(segs);
    }

    /// Путь до сегмента `index` включительно, через `/`.
    pub fn path_to(&self, index: usize) -> String {
        let parts = &self.segments[..(index + 1).min(self.segments.len())];
        let mut s = String::new();
        for p in parts {
            if !s.is_empty() && !s.ends_with('/') {
                s.push('/');
            }
            s.push_str(p);
        }
        s
    }

    /// Спуститься глубже: добавить сегмент.
    pub fn push(&mut self, segment: &str) {
        self.segments.push(segment.into());
        self.cur = self.segments.len() - 1;
    }

    /// Подняться: оставить сегменты `0..=index`.
    pub fn truncate(&mut self, index: usize) {
        self.segments.truncate(index + 1);
        self.cur = self.segments.len().saturating_sub(1);
    }

    /// Выбранный клавиатурой сегмент.
    pub fn current(&self) -> usize {
        self.cur
    }

    /// Раскладка по ширине: (номер сегмента или `None` для `…`, x, ширина).
    /// Если всё не помещается, первые сегменты заменяются на `…`.
    fn layout(&self) -> Vec<(Option<usize>, usize, usize)> {
        let w = self.vs.size.x.max(0) as usize;
        let sep = str_width(&self.separator);
        let widths: Vec<usize> = self.segments.iter().map(|s| str_width(s) + 2).collect();
        let total = |from: usize, ellipsis: bool| -> usize {
            let n = self.segments.len() - from;
            widths[from..].iter().sum::<usize>() + sep * n.saturating_sub(1) + if ellipsis { 3 + sep } else { 0 }
        };
        // Сколько первых сегментов спрятать.
        let mut skip = 0;
        while skip + 1 < self.segments.len() && total(skip, skip > 0) > w {
            skip += 1;
        }
        let mut out = Vec::new();
        let mut x = 0;
        if skip > 0 {
            out.push((None, x, 3));
            x += 3 + sep;
        }
        for (i, &sw) in widths.iter().enumerate().skip(skip) {
            out.push((Some(i), x, sw));
            x += sw + sep;
        }
        out
    }

    /// Сегмент под клеткой `x` (для щелчка мышью).
    pub fn segment_at(&self, x: i32) -> Option<usize> {
        let x = usize::try_from(x).ok()?;
        self.layout().into_iter().find(|&(_, sx, sw)| x >= sx && x < sx + sw).and_then(|(i, _, _)| i)
    }

    fn choose(&mut self, i: usize, ctx: &mut Ctx) {
        self.cur = i;
        ctx.message(cm::BREADCRUMB_SELECTED, Info::Progress { id: self.vs.id, value: i as i64 });
    }
}

impl View for Breadcrumbs {
    fn size_hint(&self) -> Option<Point> {
        let w: usize =
            self.segments.iter().map(|s| str_width(s) + 2).sum::<usize>() + str_width(&self.separator) * self.segments.len().saturating_sub(1);
        Some(Point::new(w as i32, 1))
    }
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let (normal, sep_c, sel, last) = (dc.color(1), dc.color(2), dc.color(3), dc.color(4));
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', sep_c, w);
        let n = self.segments.len();
        for (k, (seg, x, sw)) in self.layout().into_iter().enumerate() {
            if k > 0 {
                b.move_str_limited(x - str_width(&self.separator), &self.separator, sep_c, w.saturating_sub(x - str_width(&self.separator)));
            }
            if x >= w {
                break;
            }
            let (text, attr) = match seg {
                None => ("…", sep_c),
                Some(i) => {
                    let a = if self.vs.is_focused() && i == self.cur {
                        sel
                    } else if i + 1 == n {
                        last
                    } else {
                        normal
                    };
                    (self.segments[i].as_str(), a)
                }
            };
            b.move_char(x, ' ', attr, sw.min(w - x));
            b.move_str_limited(x + 1, text, attr, w.saturating_sub(x + 1));
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        BREADCRUMBS_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if self.segments.is_empty() {
            return;
        }
        match ev {
            Event::MouseDown(m) => {
                let x = self.vs.make_local(m.pos).x;
                if let Some(i) = self.segment_at(x) {
                    self.choose(i, ctx);
                }
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() && k.mods == Mods::NONE => {
                let last = self.segments.len() - 1;
                match k.key {
                    Key::Left => self.cur = self.cur.saturating_sub(1),
                    Key::Right => self.cur = (self.cur + 1).min(last),
                    Key::Home => self.cur = 0,
                    Key::End => self.cur = last,
                    Key::Enter | Key::Char(' ') => self.choose(self.cur, ctx),
                    _ => return,
                }
                ev.clear();
            }
            _ => {}
        }
    }

    fn has_data(&self) -> bool {
        false
    }

    fn get_data(&self) -> Value {
        Value::List(self.segments.iter().map(|s| Value::Str(s.clone())).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KeyEvent, MouseEvent, MB_LEFT};
    use crate::view::sf;

    #[test]
    fn path_layout_and_click() {
        let mut ctx = Ctx::new();
        let mut b = Breadcrumbs::from_path(Rect::new(0, 0, 40, 1), "C:\\Users\\makar\\Документы");
        assert_eq!(b.segments(), &["C:", "Users", "makar", "Документы"]);
        assert_eq!(b.path_to(1), "C:/Users");
        // « C: » занимает 0..4, разделитель « › » — 4..7, « Users » — 7..14.
        assert_eq!(b.segment_at(1), Some(0));
        assert_eq!(b.segment_at(5), None);
        assert_eq!(b.segment_at(8), Some(1));
        // Уже выбранный элемент: щелчок не добавляет в почту запрос фокуса.
        b.vs.state |= sf::SELECTED;
        let m = MouseEvent { pos: Point::new(8, 0), buttons: MB_LEFT, ..Default::default() };
        b.handle_event(&mut Event::MouseDown(m), &mut ctx);
        assert_eq!(ctx.outbox.len(), 1);
        b.truncate(1);
        assert_eq!(b.segments(), &["C:", "Users"]);
        let b = Breadcrumbs::from_path(Rect::new(0, 0, 40, 1), "/usr/local/bin");
        assert_eq!(b.path_to(2), "/usr/local");
    }

    #[test]
    fn collapses_and_keys() {
        let mut ctx = Ctx::new();
        let mut b = Breadcrumbs::new(Rect::new(0, 0, 22, 1), &["один", "два", "три", "четыре"]);
        // Целиком нужно 6+5+5+8 + 3*3 = 33 клетки — первые сегменты свернутся.
        let l = b.layout();
        assert_eq!(l[0].0, None);
        assert_eq!(l.last().unwrap().0, Some(3));
        b.vs.state |= sf::SELECTED | sf::FOCUSED;
        for k in [Key::Left, Key::Left, Key::Enter] {
            b.handle_event(&mut Event::KeyDown(KeyEvent::new(k, Mods::NONE)), &mut ctx);
        }
        assert_eq!(b.current(), 1);
        assert_eq!(ctx.outbox.len(), 1);
    }
}
