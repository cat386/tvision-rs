//! Главное окно среды и палитра виджетов.

use super::*;

use crate::props::props_to_grid;

/// Редактор свойств формы на базе [`PropertyGrid`].
pub struct PropEditor {
    grid: PropertyGrid,
}

impl PropEditor {
    pub fn new(bounds: Rect) -> Self {
        PropEditor { grid: PropertyGrid::new(bounds) }
    }

    pub fn grid(&self) -> &PropertyGrid {
        &self.grid
    }

    pub fn set_rows(&mut self, list: &[crate::props::Prop]) {
        let nw = list.iter().map(|p| tvision::text::cstr_width(p.label)).max().unwrap_or(8).clamp(8, 28) as i32;
        self.grid.name_width = nw;
        self.grid.set_properties(props_to_grid(list));
    }

    pub(super) fn commit(&mut self) {
        self.grid.valid(cm::VALID, &mut Ctx::new());
    }
}

impl View for PropEditor {
    tvision::impl_view_basics_field!(grid);

    fn size_policy(&self) -> tvision::layout::SizePolicy {
        // Как у прежней таблицы свойств: забирает высоту столбца.
        tvision::layout::SizePolicy::EXPANDING
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.grid.draw(dc);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if let Some(m) = ev.broadcast() {
            if m.command == cm::PROPGRID_VALUE_CHANGED {
                if let Info::Text { id, text } = &m.info {
                    if *id == self.grid.vs.id {
                        ctx.post_command(CM_PROP_GRID_CHANGED, Info::Str(text.clone()));
                        ev.clear();
                        return;
                    }
                }
            }
        }
        self.grid.handle_event(ev, ctx);
    }

    fn exec_result(&mut self, tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        self.grid.exec_result(tag, command, view, ctx);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.grid.change_bounds(bounds);
    }

    fn palette(&self) -> &'static [u8] {
        PROPGRID_PALETTE
    }
}

/// Пункты палитры: раскладки, распорки, виджеты.
pub fn palette_items() -> Vec<String> {
    let mut v: Vec<String> = vec![
        format!("{} Строка (HBox)", LayoutKind::HBox.icon()),
        format!("{} Столбец (VBox)", LayoutKind::VBox.icon()),
        format!("{} Сетка (Grid)", LayoutKind::Grid.icon()),
        format!("{} Форма (Form)", LayoutKind::Form.icon()),
        format!("{STRETCH_ICON} Пружина (stretch)"),
        format!("{SPACE_ICON} Промежуток (space)"),
    ];
    v.extend(WidgetKind::ALL.iter().map(|k| format!("{} {}", k.icon(), k.title())));
    v
}

/// Новый узел для пункта палитры.
pub fn palette_node(doc: &FormDoc, i: usize) -> Option<Node> {
    Some(match i {
        0 => Node::layout(LayoutKind::HBox),
        1 => Node::layout(LayoutKind::VBox),
        2 => Node::layout(LayoutKind::Grid),
        3 => Node::layout(LayoutKind::Form),
        4 => Node::stretch(1),
        5 => Node::space(1),
        _ => {
            let k = *WidgetKind::ALL.get(i - 6)?;
            Node::widget(Widget::new(k, &doc.unique_name(k.prefix())))
        }
    })
}

// ----------------------------------------------------------------------
// Главное окно
// ----------------------------------------------------------------------

/// Клавиши разделителя палитры и дерева: Ctrl+↑/↓ уже двигают виджет
/// в форме, поэтому — Alt+↑/↓.
pub const SPLIT_UP: KeyEvent = KeyEvent::new(Key::Up, Mods::ALT);
pub const SPLIT_DOWN: KeyEvent = KeyEvent::new(Key::Down, Mods::ALT);

/// Наименьшая высота палитры и дерева объектов при сдвиге разделителя.
pub const SPLIT_MIN: i32 = 3;

/// Главное окно: Enter и двойной щелчок в палитре — «добавить», в
/// свойствах — «изменить»; при несохранённой форме выход сначала
/// спрашивает. Палитру и дерево объектов делит [`Splitter`]: его тащат
/// мышью или двигают Alt+↑/↓, двойной щелчок возвращает на место.
pub struct MainWindow {
    pub win: Window,
    pub palette: ViewId,
    pub tree: ViewId,
    pub canvas: ViewId,
    pub props: ViewId,
    /// Разделитель палитры и дерева объектов.
    pub splitter: ViewId,
    /// Есть несохранённые изменения (общий с [`Ide`]).
    pub dirty: Rc<Cell<bool>>,
    /// Остальные части окна — чтобы пересобрать раскладку.
    parts: Parts,
    /// Положение разделителя и высота окна, по которым последний раз
    /// настроены доли палитры и дерева.
    split_seen: (i32, i32),
    pub(super) allow_quit: bool,
}

/// Заголовки и линии главного окна.
#[derive(Clone, Copy)]
struct Parts {
    h_palette: ViewId,
    h_tree: ViewId,
    h_canvas: ViewId,
    h_props: ViewId,
    line_left: ViewId,
    line_right: ViewId,
}

impl MainWindow {
    pub fn new(r: Rect, dirty: Rc<Cell<bool>>) -> Self {
        let mut win = Window::new(r, "TVCreator", 0);
        win.flags &= !wf::CLOSE; // главное окно не закрывается
        let h1 = win.add(StaticText::new(Rect::default(), "Виджеты"));
        let mut pal = ListBox::new(Rect::default(), 1, None);
        pal.set_items(palette_items());

        let palette = win.add(pal);
        let h2 = win.add(StaticText::new(Rect::default(), "Объекты"));
        let tree = win.add(TreeView::new(Rect::default(), vec![], None, None));
        let h3 = win.add(StaticText::new(Rect::default(), "Форма"));
        let canvas = win.add(Canvas::new());
        let h4 = win.add(StaticText::new(Rect::default(), "Свойства"));
        let props = win.add(PropEditor::new(Rect::default()));
        // Само окно — тоже раскладкой: левая колонка, холст, свойства 1 : 3 : 2.

        let line_left = win.add(Line::vertical(Rect::default()).to_frame());
        let line_right = win.add(Line::vertical(Rect::default()).to_frame());
        // Заголовок «Объекты» едет вместе с разделителем, дерево под ним
        // меняет высоту.
        let splitter = win.add(
            Splitter::horizontal(Rect::default())
                .between(&[palette], &[tree])
                .moving(&[h2])
                .min_sizes(SPLIT_MIN, SPLIT_MIN)
                .keys(SPLIT_UP, SPLIT_DOWN),
        );
        let parts = Parts { h_palette: h1, h_tree: h2, h_canvas: h3, h_props: h4, line_left, line_right };
        let mut mw = MainWindow { win, palette, tree, canvas, props, splitter, dirty, parts, split_seen: (0, 0), allow_quit: false };
        mw.relayout(1, 2);
        mw
    }

    /// Расставить окно раскладкой; палитра и дерево делят высоту левой
    /// колонки в долях `top : bottom`.
    fn relayout(&mut self, top: u16, bottom: u16) {
        let p = self.parts;
        self.win.set_layout(
            HBox::new()
                // Первый столбец: палитра, разделитель, дерево объектов.
                .add(
                    item(
                        VBox::new()
                            .add(p.h_palette)
                            .add(item(self.palette).stretch(top.max(1)))
                            .add(self.splitter)
                            .add(p.h_tree)
                            .add(item(self.tree).stretch(bottom.max(1))),
                    )
                    .stretch(1)
                    .min_width(30),
                )
                // Второй столбец
                .add(p.line_left)
                .add(item(VBox::new().add(p.h_canvas).add(item(self.canvas).stretch(1))).stretch(3))
                // Третий столбец
                .add(p.line_right)
                .add(item(VBox::new().add(p.h_props).add(item(self.props).stretch(1).min_height(6))).stretch(2).min_width(40)),
        );
        self.split_seen = (self.split_pos(), self.win.group.vs.size.y);
    }

    /// Положение разделителя (y в окне).
    fn split_pos(&self) -> i32 {
        self.win.group.find::<Splitter>(self.splitter).map_or(0, |s| s.position())
    }

    fn height_of(&self, id: ViewId) -> i32 {
        self.win.group.child(id).map_or(0, |v| v.vs().size.y)
    }

    /// Разделитель сдвинули (мышью или клавишами): запомнить новые доли
    /// палитры и дерева в раскладке, чтобы изменение размера окна их
    /// сохраняло, а не возвращало 1 : 2. Сдвиг из-за изменения размера
    /// окна доли не меняет — иначе они «плыли» бы от округления.
    fn sync_split(&mut self) {
        let (pos, height) = (self.split_pos(), self.win.group.vs.size.y);
        if (pos, height) == self.split_seen {
            return;
        }
        if height != self.split_seen.1 {
            self.split_seen = (pos, height);
            return;
        }
        let (top, bottom) = (self.height_of(self.palette), self.height_of(self.tree));
        self.relayout(top.clamp(1, u16::MAX as i32) as u16, bottom.clamp(1, u16::MAX as i32) as u16);
        // Раскладка по тем же долям ставит разделитель туда же; на случай
        // расхождения в клетку — вернуть его под мышь.
        if self.split_pos() != pos {
            self.win.group.move_splitter(self.splitter, pos);
            self.split_seen = (self.split_pos(), height);
        }
    }

    fn current_id(&self) -> Option<ViewId> {
        self.win.group.current.map(|i| self.win.group.children[i].vs().id)
    }
}

impl View for MainWindow {
    tvision::impl_group_basics!(win.group);

    fn as_window(&self) -> Option<&Window> {
        Some(&self.win)
    }

    fn as_window_mut(&mut self) -> Option<&mut Window> {
        Some(&mut self.win)
    }
    fn draw(&self, dc: &mut DrawCtx) {
        self.win.draw_window(dc);
    }
    fn palette(&self) -> &'static [u8] {
        self.win.palette
    }
    fn set_state(&mut self, flag: u16, enable: bool) {
        self.win.set_window_state(flag, enable);
    }
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        let double = matches!(ev, Event::MouseDown(m) if m.double);
        // Двойной щелчок по разделителю — исходные доли палитры и дерева
        // (1 : 2). Свой «дом» разделителя не годится: он запомнен до
        // раскладки. И щелчок не должен дойти до «добавить из палитры».
        if let Event::MouseDown(m) = ev {
            let local = self.win.group.vs.make_local(m.pos);
            let on_splitter = self.win.group.child(self.splitter).is_some_and(|s| s.vs().bounds().contains(local));
            if m.double && on_splitter {
                self.relayout(1, 2);
                ev.clear();
                return;
            }
        }
        self.win.handle_window_event(ev, ctx);
        self.sync_split();
        let enter = matches!(ev, Event::KeyDown(k) if k.key == Key::Enter && k.mods == Mods::NONE);
        if enter || double {
            let cur = self.current_id();
            if cur == Some(self.palette) {
                ctx.post_command(CM_ADD, Info::None);
                ev.clear();
            } else if cur == Some(self.props) {
                ctx.post_command(CM_PROP_EDIT, Info::None);
                ev.clear();
            }
        }
    }
    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        if command == cm::QUIT && !self.allow_quit {
            ctx.post_command(CM_EXIT, Info::None); // спросить «Сохранить?»
            return false;
        }
        self.win.group.valid(command, ctx)
    }
}
