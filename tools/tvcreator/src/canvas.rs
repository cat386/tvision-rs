//! Холст дизайнера: собранная форма, выделение, выбор мышью.
//!
//! Виджеты формы — настоящие (их собирает [`crate::build`]), но события
//! им не передаются: щелчок только выбирает элемент, как в Qt Designer.

use tvision::layout::SizePolicy;
use tvision::view::default_handle_event;
use tvision::*;

use crate::build::Built;
use crate::props::Sel;

/// Где на холсте левый верхний угол формы.
pub const FORM_OFFSET: Point = Point::new(2, 1);

/// Цвет пометок выделения: жёлтый на красном.
const MARK: Attr = 0x4E;

pub struct Canvas {
    pub vs: ViewState,
    pub built: Option<Built>,
    /// Что выделено (рисуется пометками).
    pub selected: Sel,
    /// Выбор мышью, который ещё не забрала среда.
    pub picked: Option<Sel>,
    /// Тема формы: палитра приложения, в которой рисовать форму
    /// (`None` — как у самой среды) и её имя для подсказки.
    pub form_theme: Option<(String, Vec<Attr>)>,
    pub(crate) scroller: Scroller,
}

impl Canvas {
    pub fn new() -> Self {
        let mut vs = ViewState::new(Rect::default());
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Canvas { vs, built: None, selected: Sel::Form, picked: None, form_theme: None, scroller: Scroller::default() }
    }

    pub(crate) fn scroll_limit(&mut self) {
        let size = self.built.as_ref().map_or(Point::default(), |b| b.group().vs.size);
        self.scroller.set_limit(size.x + FORM_OFFSET.x + 2, size.y + FORM_OFFSET.y + 4, self.vs.size);
    }

    pub(crate) fn reveal_selected(&mut self) {
        self.scroll_limit();
        let r = self.selection_rect().unwrap_or(Rect::new(0, 0, 1, 1)).moved(FORM_OFFSET.x, FORM_OFFSET.y);
        let delta = self.scroller.delta;
        let axis = |a: i32, b: i32, d: i32, size: i32| {
            if a < d || b - a >= size {
                a.max(0)
            } else if b >= d + size {
                b - size + 1
            } else {
                d
            }
        };
        self.scroller.scroll_to(axis(r.a.x, r.b.x, delta.x, self.vs.size.x), axis(r.a.y, r.b.y, delta.y, self.vs.size.y), self.vs.size);
    }

    /// Прямоугольник выделенного в координатах формы.
    pub fn selection_rect(&self) -> Option<Rect> {
        let b = self.built.as_ref()?;
        let size = b.group().vs.size;
        let inner = Rect::new(1, 1, size.x - 1, size.y - 1);
        match &self.selected {
            Sel::Form => None,
            Sel::Node(p) if p.is_empty() => Some(inner),
            Sel::Node(p) => {
                // Виджет — его границы; раскладка — все её виджеты вместе.
                let mut r: Option<Rect> = None;
                for (q, id) in &b.ids {
                    if q.starts_with(p) {
                        if let Some(v) = b.group().view(*id) {
                            let vb = v.vs().bounds();
                            r = Some(match r {
                                Some(x) => x.union(&vb),
                                None => vb,
                            });
                        }
                    }
                }
                r
            }
        }
    }

    /// Что под точкой (координаты холста).
    pub fn pick(&self, p: Point) -> Option<Sel> {
        let b = self.built.as_ref()?;
        let q = p - FORM_OFFSET + self.scroller.delta;
        let size = b.group().vs.size;
        if !Rect::new(0, 0, size.x, size.y).contains(q) {
            return None;
        }
        // Сверху вниз: последний вставленный — верхний.
        for c in b.group().children.iter().rev() {
            if c.vs().bounds().contains(q) {
                if let Some(path) = b.path_of(c.vs().id) {
                    return Some(Sel::Node(path.to_vec()));
                }
            }
        }
        Some(Sel::Form)
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas::new()
    }
}

impl View for Canvas {
    tvision::impl_view_basics!();

    fn size_policy(&self) -> SizePolicy {
        SizePolicy::EXPANDING
    }

    fn draw(&self, dc: &mut DrawCtx) {
        let size = self.vs.size;
        let bg = dc.map_color(4);
        dc.fill(Rect::new(0, 0, size.x, size.y), '░', bg);
        let Some(b) = &self.built else { return };
        let fs = b.group().vs.size;
        let offset = FORM_OFFSET - self.scroller.delta;
        {
            let r = Rect::new(offset.x, offset.y, offset.x + fs.x, offset.y + fs.y);
            match &self.form_theme {
                Some((_, pal)) => {
                    let mut sub = dc.sub_themed(r, b.view.palette(), pal);
                    b.view.draw(&mut sub);
                }
                None => {
                    let mut sub = dc.sub_root(r, b.view.palette());
                    b.view.draw(&mut sub);
                }
            }
        }
        if let Some(r) = self.selection_rect() {
            let r = r.moved(offset.x, offset.y);
            for y in r.a.y..r.b.y.max(r.a.y + 1) {
                dc.write_char(r.a.x - 1, y, '►', MARK, 1);
                dc.write_char(r.b.x, y, '◄', MARK, 1);
            }
        }
        // Подсказка под формой.
        let y = offset.y + fs.y + 1;
        if y < size.y {
            let hint = if b.ids.is_empty() {
                "Пустая форма: выберите элемент в палитре и нажмите Ins"
            } else {
                "Щелчок — выбрать элемент; свойства — справа"
            };
            let a = dc.map_color(6);
            dc.write_str(offset.x, y, hint, a);
            let info = format!("{} × {}", fs.x, fs.y);
            dc.write_str(offset.x + fs.x - info.chars().count() as i32, offset.y + fs.y, &info, a);
            if let Some((name, _)) = &self.form_theme {
                dc.write_str(offset.x, y + 1, &format!("Тема формы: {}", name), a);
            }
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        self.scroll_limit();
        if let Some(k) = ev.key() {
            if k.mods == Mods::NONE {
                let paths: Vec<Vec<usize>> = self.built.as_ref().map(|b| b.ids.iter().map(|(path, _)| path.clone()).collect()).unwrap_or_default();
                if !paths.is_empty() {
                    let index = match &self.selected {
                        Sel::Node(path) => paths.iter().position(|p| p == path),
                        Sel::Form => None,
                    };
                    let next = match k.key {
                        Key::Down | Key::Right => Some(index.map_or(0, |i| (i + 1).min(paths.len() - 1))),
                        Key::Up | Key::Left => Some(index.map_or(paths.len() - 1, |i| i.saturating_sub(1))),
                        Key::Home => Some(0),
                        Key::End => Some(paths.len() - 1),
                        _ => None,
                    };
                    if let Some(i) = next {
                        self.selected = Sel::Node(paths[i].clone());
                        self.picked = Some(self.selected.clone());
                        ev.clear();
                    }
                }
            }
            self.scroller.handle(ev, self.vs.size, self.vs.is_focused());
            self.scroller.sync(self.vs.size, ctx);
        }
        if let Event::MouseDown(m) = ev {
            let p = self.vs.make_local(m.pos);
            if let Some(s) = self.pick(p) {
                self.selected = s.clone();
                self.picked = Some(s);
            }
            ev.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::build;
    use crate::model::Node;
    use crate::model::*;

    #[test]
    fn scrolled_hit_testing_and_reveal() {
        let mut d = FormDoc::new("T");
        d.auto_size = false;
        d.size = (120, 70);
        d.insert(&[], Node::widget(Widget::new(WidgetKind::Button, "a")));
        let mut c = Canvas::new();
        c.vs.size = Point::new(30, 12);
        c.built = Some(build(&d));
        c.selected = Sel::Node(vec![0]);
        c.scroller.delta = Point::new(10, 5);
        c.reveal_selected();
        let r = c.selection_rect().unwrap();
        let p = r.a + FORM_OFFSET - c.scroller.delta;
        assert_eq!(c.pick(p), Some(Sel::Node(vec![0])));
        assert!(c.vs.extent().contains(p));
        c.scroll_limit();
        assert!(c.scroller.limit.x >= 120);
    }

    #[test]
    fn arrow_keys_move_canvas_selection() {
        let mut d = FormDoc::new("T");
        d.insert(&[], Node::widget(Widget::new(WidgetKind::Button, "a")));
        d.insert(&[], Node::widget(Widget::new(WidgetKind::Button, "b")));
        let mut c = Canvas::new();
        c.built = Some(build(&d));
        c.selected = Sel::Node(vec![0]);
        let mut ctx = Ctx::new();
        let mut ev = Event::KeyDown(KeyEvent::new(Key::Down, Mods::NONE));
        c.handle_event(&mut ev, &mut ctx);
        assert_eq!(c.selected, Sel::Node(vec![1]));
        assert_eq!(c.picked, Some(Sel::Node(vec![1])));
    }

    #[test]
    fn pick_and_highlight() {
        let mut d = FormDoc::new("T");
        let row = d.insert(&[], Node::layout(LayoutKind::HBox));
        d.insert(&row, Node::widget(Widget::new(WidgetKind::Button, "a")));
        d.insert(&row, Node::widget(Widget::new(WidgetKind::Button, "b")));
        let mut c = Canvas::new();
        c.built = Some(build(&d));
        let b_bounds = c.built.as_ref().unwrap().group().view(c.built.as_ref().unwrap().id_of(&[0, 1]).unwrap()).unwrap().vs().bounds();
        // Щелчок по второй кнопке.
        let at = b_bounds.a + FORM_OFFSET;
        assert_eq!(c.pick(at), Some(Sel::Node(vec![0, 1])));
        // По пустому месту формы — сама форма; мимо формы — ничего.
        assert_eq!(c.pick(FORM_OFFSET + Point::new(1, 1)), Some(Sel::Form));
        assert_eq!(c.pick(Point::new(0, 0)), None);
        // Выделение раскладки — обе кнопки.
        c.selected = Sel::Node(vec![0]);
        let r = c.selection_rect().unwrap();
        assert_eq!(r.b, b_bounds.b);
    }
}
