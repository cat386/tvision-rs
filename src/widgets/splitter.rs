//! Разделитель (`Splitter`): линия между двумя частями окна, которую
//! можно передвинуть мышью или клавишами.
//!
//! ```text
//! ╔═[■]════════════════╤═════════ Склад ═══════════════╗
//! ║ ▾ Продукты         │ Артикул │ Наименование        ║
//! ║   ├─ Овощи         │ П-101   │ Картофель           ║
//! ║   └─ Фрукты        ◄─ тащите мышью или Ctrl+←/→     ║
//! ╚════════════════════╧═══════════════════════════════╝
//! ```
//!
//! Разделитель — это [`Line`], которая знает своих соседей: представления
//! «до» неё (слева или сверху) и «после» (справа или снизу). Когда
//! разделитель двигается, у соседей «до» сдвигается дальний край, у
//! соседей «после» — ближний, а сам разделитель встаёт между ними. Соседей
//! может быть несколько с каждой стороны: например, таблица и строка
//! ввода под ней. Представления, которые должны ехать вместе с
//! разделителем, не меняя размера (полоса прокрутки у края списка), —
//! [`Splitter::moving`]. Все они должны лежать в той же группе (окне),
//! что и разделитель.
//!
//! Как и [`Line`], разделитель соединяется с рамкой окна и другими
//! линиями (`╤`, `╧`, `┼`). Пока его тащат мышью, он рисуется двойной
//! линией. Двойной щелчок возвращает его на место, где он был при создании.
//!
//! Двигает соседей владелец (группа): разделитель просит его через
//! [`Ctx::move_splitter`], а владелец ограничивает сдвиг наименьшими
//! размерами соседей ([`Splitter::min_sizes`]) и рассылает соседям
//! `cm::SPLITTER_MOVED`. Положение разделителя — [`Splitter::position`];
//! чтобы восстановить сохранённое положение при построении окна, вызовите
//! [`crate::Group::move_splitter`].
//!
//! ```no_run
//! use tvision::*;
//!
//! let mut w = Window::new(Rect::new(0, 0, 60, 16), "Два списка", 1);
//! let left = w.add(ListBox::new(Rect::new(1, 1, 20, 15), 1, None));
//! let right = w.add(ListBox::new(Rect::new(21, 1, 59, 15), 1, None));
//! w.add(
//!     Splitter::vertical(Rect::new(20, 1, 21, 15))
//!         .between(&[left], &[right])
//!         .to_frame()
//!         .keys(KeyEvent::new(Key::Left, Mods::CTRL), KeyEvent::new(Key::Right, Mods::CTRL)),
//! );
//! ```

use crate::boxdraw::Segment;
use crate::event::{Event, KeyEvent};
use crate::geometry::{Point, Rect};
use crate::layout::SizePolicy;
use crate::view::{gf, of, Ctx, DrawCtx, Phase, View, ViewId};
use crate::widgets::line::{segment_of, Line, LineStyle};

/// Наименьший размер соседа вдоль оси движения по умолчанию.
pub const DEFAULT_MIN_PANE: i32 = 3;

/// Разделитель между частями окна.
pub struct Splitter {
    /// Сама линия: положение, направление, вид, «до рамки».
    pub line: Line,
    /// Соседи слева (сверху): у них двигается правый (нижний) край.
    pub before: Vec<ViewId>,
    /// Соседи справа (снизу): у них двигается левый (верхний) край.
    pub after: Vec<ViewId>,
    /// «Прилипшие» представления: двигаются целиком вместе с разделителем,
    /// не меняя размера (например, полоса прокрутки у правого края списка).
    pub moving: Vec<ViewId>,
    /// Наименьшая ширина (высота) соседей «до».
    pub min_before: i32,
    /// Наименьшая ширина (высота) соседей «после».
    pub min_after: i32,
    /// Клавиши «на клетку назад» и «на клетку вперёд».
    keys: Option<(KeyEvent, KeyEvent)>,
    /// Вид линии вне перетаскивания (во время перетаскивания — двойная).
    style: LineStyle,
    /// Разделитель тащат мышью.
    dragging: bool,
    /// Начальное положение — для двойного щелчка.
    home: i32,
}

impl Splitter {
    fn with_line(line: Line) -> Self {
        let mut line = line;
        // Разделитель тянется вдоль себя вместе с окном: вертикальный — по
        // высоте, горизонтальный — по ширине. Поперёк не двигается: при
        // изменении размера окна меняется правая (нижняя) часть.
        line.vs.grow_mode = if line.vertical { gf::GROW_HI_Y } else { gf::GROW_HI_X };
        // POST_PROCESS — чтобы клавиши перемещения работали, когда фокус у
        // соседа (сам разделитель фокус не получает и в Tab не участвует).
        line.vs.options |= of::POST_PROCESS;
        let home = if line.vertical { line.vs.origin.x } else { line.vs.origin.y };
        let style = line.style;
        Splitter {
            line,
            before: Vec::new(),
            after: Vec::new(),
            moving: Vec::new(),
            min_before: DEFAULT_MIN_PANE,
            min_after: DEFAULT_MIN_PANE,
            keys: None,
            style,
            dragging: false,
            home,
        }
    }

    /// Вертикальный разделитель (двигается влево-вправо) шириной в одну
    /// клетку: соседи — слева и справа.
    pub fn vertical(bounds: Rect) -> Self {
        Self::with_line(Line::vertical(bounds))
    }

    /// Горизонтальный разделитель (двигается вверх-вниз) высотой в одну
    /// клетку: соседи — сверху и снизу.
    pub fn horizontal(bounds: Rect) -> Self {
        Self::with_line(Line::horizontal(bounds))
    }

    /// Соседи: `before` — слева (сверху), `after` — справа (снизу).
    pub fn between(mut self, before: &[ViewId], after: &[ViewId]) -> Self {
        self.before = before.to_vec();
        self.after = after.to_vec();
        self
    }

    /// Представления, которые едут вместе с разделителем, не меняя
    /// размера. Типичный случай — полоса прокрутки списка, стоящая вплотную
    /// к разделителю: список (сосед «до») сужается или расширяется, а
    /// полоса просто сдвигается, оставаясь у его правого края. На
    /// ограничение сдвига они не влияют.
    pub fn moving(mut self, ids: &[ViewId]) -> Self {
        self.moving = ids.to_vec();
        self
    }

    /// Наименьшие размеры соседей вдоль оси движения (по умолчанию
    /// [`DEFAULT_MIN_PANE`]).
    pub fn min_sizes(mut self, before: i32, after: i32) -> Self {
        self.min_before = before.max(0);
        self.min_after = after.max(0);
        self
    }

    /// Клавиши, которые двигают разделитель на клетку назад и вперёд,
    /// например Ctrl+← / Ctrl+→. Работают, пока окно разделителя активно,
    /// если клавишу не забрал элемент в фокусе (строка ввода сама
    /// использует Ctrl+←/→ для перехода по словам).
    pub fn keys(mut self, back: KeyEvent, forward: KeyEvent) -> Self {
        self.keys = Some((back, forward));
        self
    }

    /// Свой режим изменения размера (`gf::*`) вместо стандартного.
    /// Стандартный: вертикальный тянется по высоте окна (`GROW_HI_Y`),
    /// горизонтальный — по ширине (`GROW_HI_X`), положение не меняется.
    /// Если, например, при растягивании окна должна расти верхняя часть,
    /// а нижняя — оставаться той же высоты, горизонтальному разделителю
    /// нужен `GROW_HI_X | GROW_LO_Y | GROW_HI_Y` (он едет вниз вместе с
    /// нижним краем окна).
    pub fn grow(mut self, grow_mode: u8) -> Self {
        self.line.vs.grow_mode = grow_mode;
        self
    }

    /// Двойная линия.
    pub fn double(mut self) -> Self {
        self.line.style = LineStyle::Double;
        self.style = LineStyle::Double;
        self
    }

    /// Тянуть линию до рамки окна (`╤ … ╧`), см. [`Line::to_frame`].
    pub fn to_frame(mut self) -> Self {
        self.line.to_frame = true;
        self
    }

    /// Id разделителя.
    pub fn id(&self) -> ViewId {
        self.line.vs.id
    }

    /// Вертикальный ли разделитель.
    pub fn is_vertical(&self) -> bool {
        self.line.vertical
    }

    /// Положение: x вертикального или y горизонтального разделителя в
    /// координатах владельца. Его удобно сохранить в настройках.
    pub fn position(&self) -> i32 {
        if self.line.vertical {
            self.line.vs.origin.x
        } else {
            self.line.vs.origin.y
        }
    }

    /// Координата мыши вдоль оси движения.
    fn along(&self, p: Point) -> i32 {
        if self.line.vertical {
            p.x
        } else {
            p.y
        }
    }
}

impl View for Splitter {
    crate::impl_view_basics_field!(line);

    /// Рисует простую черту; соединения с рамкой дорисовывает группа —
    /// как у [`Line`].
    fn draw(&self, dc: &mut DrawCtx) {
        self.line.draw(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.line.palette()
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        let id = self.id();
        match ev {
            // Нажали на линию: захватываем мышь до отпускания кнопки.
            Event::MouseDown(m) => {
                if m.double {
                    // Двойной щелчок — на исходное место.
                    ctx.move_splitter(id, self.home);
                } else {
                    self.dragging = true;
                    self.line.style = LineStyle::Double;
                    ctx.grab_mouse(id);
                }
                ev.clear();
            }
            // Тащим: просим владельца поставить линию под мышь. Координаты
            // мыши уже в системе владельца — той же, что и положение линии.
            Event::MouseMove(m) | Event::MouseAuto(m) if self.dragging => {
                let to = self.along(m.pos);
                if to != self.position() {
                    ctx.move_splitter(id, to);
                }
                ev.clear();
            }
            Event::MouseUp(_) if self.dragging => {
                self.dragging = false;
                self.line.style = self.style;
                ctx.release_mouse();
                ev.clear();
            }
            // Клавиши — только в фазе «после текущего»: сначала их видит
            // элемент в фокусе.
            Event::KeyDown(k) if ctx.phase == Phase::PostProcess => {
                if let Some((back, fwd)) = self.keys {
                    let step = if k.is(back) {
                        -1
                    } else if k.is(fwd) {
                        1
                    } else {
                        0
                    };
                    if step != 0 {
                        ctx.move_splitter(id, self.position() + step);
                        ev.clear();
                    }
                }
            }
            _ => {}
        }
    }

    fn size_hint(&self) -> Option<Point> {
        self.line.size_hint()
    }

    fn size_policy(&self) -> SizePolicy {
        self.line.size_policy()
    }

    fn joins_lines(&self) -> bool {
        true
    }

    fn line_segment(&self, owner: &mut DrawCtx) -> Option<Segment> {
        let attr = owner.sub(self.line.vs.bounds(), self.line.palette()).color(1);
        segment_of(&self.line, owner, attr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{cm, Key, Mods, MouseEvent, MB_LEFT};
    use crate::platform::HeadlessBackend;
    use crate::widgets::{StaticText, Window};
    use crate::Program;

    /// Окно 30×8: слева текст, справа текст, между ними разделитель в x = 10.
    fn setup() -> (Program, ViewId, ViewId, ViewId, ViewId) {
        let mut app = Program::new(Box::new(HeadlessBackend::new(40, 12)), None, None);
        let mut w = Window::new(Rect::new(0, 0, 30, 8), "", 0);
        w.flags = 0;
        let l = w.add(StaticText::new(Rect::new(1, 1, 10, 7), "лево"));
        let r = w.add(StaticText::new(Rect::new(11, 1, 29, 7), "право"));
        let s = w.add(
            Splitter::vertical(Rect::new(10, 1, 11, 7))
                .between(&[l], &[r])
                .to_frame()
                .min_sizes(4, 5)
                .keys(KeyEvent::new(Key::Left, Mods::CTRL), KeyEvent::new(Key::Right, Mods::CTRL)),
        );
        let wid = app.insert_window(w);
        (app, wid, l, r, s)
    }

    fn bounds(app: &Program, id: ViewId) -> Rect {
        app.group.view(id).unwrap().vs().bounds()
    }

    fn mouse(app: &mut Program, ev: fn(MouseEvent) -> Event, x: i32, y: i32, double: bool) {
        let m = MouseEvent { pos: Point::new(x, y), buttons: MB_LEFT, double, ..Default::default() };
        app.handle(ev(m), None);
    }

    #[test]
    fn joins_frame_and_drags_with_mouse() {
        let (mut app, _, l, r, s) = setup();
        app.redraw();
        assert_eq!(app.screen().line_text(0).chars().nth(10), Some('╤'), "{}", app.screen_text());
        // Тащим из x = 10 в x = 15 (окно в (0, 0), значит экран = окно).
        mouse(&mut app, Event::MouseDown, 10, 3, false);
        mouse(&mut app, Event::MouseMove, 15, 3, false);
        app.redraw();
        // Пока тащим — двойная линия.
        assert_eq!(app.screen().line_text(3).chars().nth(15), Some('║'));
        mouse(&mut app, Event::MouseUp, 15, 3, false);
        assert_eq!(bounds(&app, s).a.x, 15);
        assert_eq!(bounds(&app, l), Rect::new(1, 1, 15, 7));
        assert_eq!(bounds(&app, r), Rect::new(16, 1, 29, 7));
        app.redraw();
        assert_eq!(app.screen().line_text(3).chars().nth(15), Some('│'));
        // Двойной щелчок — обратно в x = 10.
        mouse(&mut app, Event::MouseDown, 15, 3, true);
        assert_eq!(bounds(&app, s).a.x, 10);
    }

    #[test]
    fn respects_min_sizes() {
        let (mut app, _, l, r, s) = setup();
        // Влево до упора: левой части не меньше 4 клеток (1..5).
        mouse(&mut app, Event::MouseDown, 10, 3, false);
        mouse(&mut app, Event::MouseMove, 0, 3, false);
        mouse(&mut app, Event::MouseUp, 0, 3, false);
        assert_eq!(bounds(&app, l), Rect::new(1, 1, 5, 7));
        assert_eq!(bounds(&app, s).a.x, 5);
        // Вправо до упора: правой части не меньше 5 клеток.
        mouse(&mut app, Event::MouseDown, 5, 3, false);
        mouse(&mut app, Event::MouseMove, 40, 3, false);
        mouse(&mut app, Event::MouseUp, 40, 3, false);
        assert_eq!(bounds(&app, r).width(), 5);
        assert_eq!(bounds(&app, s).a.x, bounds(&app, r).a.x - 1);
    }

    #[test]
    fn keys_move_and_broadcast() {
        /// Ловит `cm::SPLITTER_MOVED`.
        struct Spy {
            vs: crate::ViewState,
            got: u32,
        }
        impl View for Spy {
            crate::impl_view_basics!();
            fn draw(&self, _: &mut DrawCtx) {}
            fn handle_event(&mut self, ev: &mut Event, _: &mut Ctx) {
                if ev.broadcast().is_some_and(|m| m.command == cm::SPLITTER_MOVED) {
                    self.got += 1;
                }
            }
        }
        let (mut app, wid, _, _, s) = setup();
        let spy = app.find_mut::<Window>(wid).unwrap().add(Spy { vs: crate::ViewState::new(Rect::default()), got: 0 });
        app.handle(Event::KeyDown(KeyEvent::new(Key::Right, Mods::CTRL)), None);
        app.handle(Event::KeyDown(KeyEvent::new(Key::Right, Mods::CTRL)), None);
        assert_eq!(bounds(&app, s).a.x, 12);
        app.handle(Event::KeyDown(KeyEvent::new(Key::Left, Mods::CTRL)), None);
        assert_eq!(bounds(&app, s).a.x, 11);
        assert_eq!(app.find::<Spy>(spy).unwrap().got, 3);
    }

    #[test]
    fn horizontal_and_window_resize() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(40, 20)), None, None);
        let mut w = Window::new(Rect::new(0, 0, 20, 12), "", 0);
        w.flags = 0;
        let top = w.add(StaticText::new(Rect::new(1, 1, 19, 5), "верх"));
        let mut bottom = StaticText::new(Rect::new(1, 6, 19, 11), "низ");
        bottom.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let bottom = w.add(bottom);
        let s = w.add(Splitter::horizontal(Rect::new(1, 5, 19, 6)).between(&[top], &[bottom]).min_sizes(2, 2));
        let wid = app.insert_window(w);
        assert!(app.find_mut::<Window>(wid).unwrap().group.move_splitter(s, 3));
        assert_eq!(bounds(&app, top), Rect::new(1, 1, 19, 3));
        assert_eq!(bounds(&app, bottom), Rect::new(1, 4, 19, 11));
        // Окно стало шире и выше: разделитель тянется по ширине, нижняя
        // часть — по высоте, а положение разделителя не меняется.
        app.find_mut::<Window>(wid).unwrap().change_bounds(Rect::new(0, 0, 26, 15));
        assert_eq!(bounds(&app, s), Rect::new(1, 3, 25, 4));
        assert_eq!(bounds(&app, bottom), Rect::new(1, 4, 25, 14));
    }
}
