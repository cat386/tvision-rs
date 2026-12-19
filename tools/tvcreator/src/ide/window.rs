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

    pub(super) fn set_link_choices(&mut self, label: &str, value: &str, choices: Vec<String>) {
        let mut rows = self.grid.properties().to_vec();
        if let Some(row) = rows.iter_mut().find(|p| p.name == label) {
            if !choices.iter().any(|s| s == value) {
                return;
            }
            row.value = choices.iter().position(|s| s == value).unwrap_or(0).to_string();
            row.kind = tvision::PropKind::Enum(choices);
        }
        self.grid.set_properties(rows);
    }

    pub(super) fn select_property(&mut self, label: &str) {
        let Some(row) = self.grid.properties().iter().position(|p| p.name == label) else { return };
        let focused = self.grid.vs.state & sf::FOCUSED;
        self.grid.vs.state |= sf::FOCUSED;
        let mut ctx = Ctx::new();
        self.grid.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::Home, Mods::CTRL)), &mut ctx);
        for _ in 0..row {
            self.grid.handle_event(&mut Event::KeyDown(KeyEvent::new(Key::Down, Mods::NONE)), &mut ctx);
        }
        self.grid.vs.state = (self.grid.vs.state & !sf::FOCUSED) | focused;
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
        if self.grid.vs.is_focused() && matches!(ev, Event::KeyDown(k) if k.key == Key::Esc && k.mods == Mods::NONE) {
            ctx.post_command(CM_REVERT_PROPERTY, Info::None);
            ev.clear();
            return;
        }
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
    let entries = [
        ("═", "Строка (HBox)"),
        ("║", "Столбец (VBox)"),
        ("▦", "Сетка (Grid)"),
        ("🧩", "Форма (Form)"),
        ("↔", "Пружина (stretch)"),
        ("·", "Промежуток (space)"),
    ];
    entries
        .into_iter()
        .chain(WidgetKind::ALL.into_iter().map(|kind| (kind.palette_icon(), kind.title())))
        .map(|(icon, title)| {
            let padding = 3usize.saturating_sub(tvision::text::str_width(icon));
            format!("{icon}{:padding$}{title}", "")
        })
        .collect()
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
    pane_left: i32,
    pane_right: i32,
    show_left: bool,
    show_props: bool,
    layout_width: i32,
    pub(super) filter: ViewId,
    category: ViewId,
    category_combo: ViewId,
    palette_map: Vec<usize>,
    palette_query: (String, String),
    force_properties: bool,
    force_palette: bool,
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
    h_scroll: ViewId,
    v_scroll: ViewId,
}

impl MainWindow {
    pub fn new(r: Rect, dirty: Rc<Cell<bool>>) -> Self {
        let mut win = Window::new(r, "TVCreator", 0);
        win.flags &= !wf::CLOSE; // главное окно не закрывается
        let h1 = win.add(StaticText::new(Rect::default(), "Виджеты"));
        let mut group = InputLine::new(Rect::new(0, 0, 24, 1), 40);
        group.set_text("Все");
        let category = win.add(group);
        let category_combo = win.add(Combo::new(Rect::new(0, 0, 3, 1), category, cbx::ONLY_LIST | cbx::NO_TRANSFER, super::palette::CATEGORIES));
        let filter = win.add(InputLine::new(Rect::new(0, 0, 24, 1), 100));
        let mut pal = ListBox::new(Rect::default(), 1, None);
        pal.set_items(palette_items());

        let palette = win.add(pal);
        let h2 = win.add(StaticText::new(Rect::default(), "Объекты"));
        let tree = win.add(TreeView::new(Rect::default(), vec![], None, None));
        let h3 = win.add(StaticText::new(Rect::default(), "Форма"));
        let h_scroll = win.add(ScrollBar::new(Rect::new(0, 0, 10, 1)));
        let v_scroll = win.add(ScrollBar::new(Rect::new(0, 0, 1, 10)));
        let mut canvas_view = Canvas::new();
        canvas_view.scroller = Scroller::new(Some(h_scroll), Some(v_scroll));
        let canvas = win.add(canvas_view);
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
        let parts = Parts { h_palette: h1, h_tree: h2, h_canvas: h3, h_props: h4, line_left, line_right, h_scroll, v_scroll };
        let mut mw = MainWindow {
            win,
            palette,
            tree,
            canvas,
            props,
            splitter,
            dirty,
            parts,
            split_seen: (0, 0),
            allow_quit: false,
            pane_left: 30,
            pane_right: 40,
            show_left: true,
            show_props: true,
            layout_width: 0,
            filter,
            category,
            category_combo,
            palette_map: (0..palette_items().len()).collect(),
            palette_query: (String::new(), "Все".into()),
            force_properties: false,
            force_palette: false,
        };
        mw.relayout(1, 2);
        if mw.win.group.child(palette).is_some_and(|v| v.vs().is_visible()) {
            mw.win.select(palette);
        } else {
            mw.win.select(canvas);
        }
        mw
    }

    /// Расставить окно раскладкой; палитра и дерево делят высоту левой
    /// колонки в долях `top : bottom`.
    fn relayout(&mut self, top: u16, bottom: u16) {
        let p = self.parts;
        let width = (self.win.group.vs.size.x - 2).max(1);
        let left = self.show_left && (width >= 70 || self.force_palette);
        let right = self.show_props && (width >= 70 || self.force_properties);
        for (ids, visible) in [
            (vec![p.h_palette, self.category, self.category_combo, self.filter, self.palette, self.splitter, p.h_tree, self.tree, p.line_left], left),
            (vec![p.h_props, self.props, p.line_right], right),
        ] {
            for id in ids {
                if let Some(v) = self.win.group.view_mut(id) {
                    v.set_state(sf::VISIBLE, visible);
                }
            }
        }
        let cap = ((width - 36) / (left as i32 + right as i32).max(1)).max(1);
        let mut row = HBox::new().spacing(0);
        if left {
            row = row
                .add(
                    item(
                        VBox::new()
                            .add(p.h_palette)
                            .add(HBox::new().spacing(0).add(item(self.category).stretch(1)).add(item(self.category_combo).fixed_width(3)))
                            .add(self.filter)
                            .add(item(self.palette).stretch(top.max(1)))
                            .add(self.splitter)
                            .add(p.h_tree)
                            .add(item(self.tree).stretch(bottom.max(1))),
                    )
                    .fixed_width(self.pane_left.min(cap)),
                )
                .add(p.line_left);
        }
        row = row.add(
            item(
                VBox::new()
                    .spacing(0)
                    .add(p.h_canvas)
                    .add(item(HBox::new().spacing(0).add(item(self.canvas).stretch(1)).add(p.v_scroll)).stretch(1))
                    .add(p.h_scroll),
            )
            .stretch(1),
        );
        if right {
            row = row
                .add(p.line_right)
                .add(item(VBox::new().add(p.h_props).add(item(self.props).stretch(1).min_height(1))).fixed_width(self.pane_right.min(cap)));
        }
        self.win.set_layout(row);
        if self.current_id().and_then(|id| self.win.group.child(id)).is_some_and(|v| !v.vs().is_visible()) {
            self.win.select(self.canvas);
        }
        self.layout_width = self.win.group.vs.size.x;
        self.split_seen = (self.split_pos(), self.win.group.vs.size.y);
    }

    pub(super) fn adapt(&mut self) {
        self.sync_palette();
        if self.layout_width != self.win.group.vs.size.x {
            let (top, bottom) = (self.height_of(self.palette), self.height_of(self.tree));
            self.relayout(top.max(1) as u16, bottom.max(1) as u16);
        }
    }

    pub(super) fn palette_selection(&self) -> Option<usize> {
        let focused = self.win.group.find::<ListBox>(self.palette)?.focused;
        self.palette_map.get(focused).copied()
    }

    fn sync_palette(&mut self) {
        let query = self.win.group.find::<InputLine>(self.filter).map(|p| p.text()).unwrap_or_default();
        let group = self.win.group.find::<InputLine>(self.category).map(|p| p.text()).unwrap_or_default();
        if self.palette_query == (query.clone(), group.clone()) {
            return;
        }
        let previous = self.palette_selection();
        self.palette_map = super::palette::palette_matches(&query, &group);
        self.palette_query = (query, group);
        let all = palette_items();
        if let Some(list) = self.win.group.find_mut::<ListBox>(self.palette) {
            list.set_items(self.palette_map.iter().map(|&i| all[i].clone()).collect());
            if let Some(index) = previous.and_then(|i| self.palette_map.iter().position(|&n| n == i)) {
                list.focus_item(index);
            }
        }
    }

    pub(super) fn panel_settings(&self) -> Json {
        Json::object(vec![
            ("left", Json::from_i64(self.pane_left as i64)),
            ("right", Json::from_i64(self.pane_right as i64)),
            ("show_left", Json::Bool(self.show_left)),
            ("show_props", Json::Bool(self.show_props)),
            ("top", Json::from_i64(self.height_of(self.palette).max(1) as i64)),
            ("bottom", Json::from_i64(self.height_of(self.tree).max(1) as i64)),
        ])
    }

    pub(super) fn apply_panel_settings(&mut self, settings: &Json) {
        self.pane_left = settings.get("left").and_then(Json::as_i64).unwrap_or(30).clamp(12, 160) as i32;
        self.pane_right = settings.get("right").and_then(Json::as_i64).unwrap_or(40).clamp(12, 160) as i32;
        self.show_left = settings.get("show_left").and_then(Json::as_bool).unwrap_or(true);
        self.show_props = settings.get("show_props").and_then(Json::as_bool).unwrap_or(true);
        let top = settings.get("top").and_then(Json::as_i64).unwrap_or(1).clamp(1, 1000) as u16;
        let bottom = settings.get("bottom").and_then(Json::as_i64).unwrap_or(2).clamp(1, 1000) as u16;
        self.relayout(top, bottom);
    }

    pub(super) fn toggle_panel(&mut self, left: bool) {
        self.force_properties = false;
        self.force_palette = false;
        if left {
            self.show_left = !self.show_left;
        } else {
            self.show_props = !self.show_props;
        }
        let (top, bottom) = (self.height_of(self.palette), self.height_of(self.tree));
        self.relayout(top.max(1) as u16, bottom.max(1) as u16);
        self.win.select(self.canvas);
    }

    pub(super) fn reveal_properties(&mut self) {
        self.show_props = true;
        self.force_properties = true;
        let (top, bottom) = (self.height_of(self.palette), self.height_of(self.tree));
        self.relayout(top.max(1) as u16, bottom.max(1) as u16);
    }

    pub(super) fn reveal_filter(&mut self) -> ViewId {
        self.show_left = true;
        self.force_palette = true;
        let (top, bottom) = (self.height_of(self.palette), self.height_of(self.tree));
        self.relayout(top.max(1) as u16, bottom.max(1) as u16);
        self.filter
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
        self.sync_palette();
        self.sync_split();
        let enter = matches!(ev, Event::KeyDown(k) if k.key == Key::Enter && k.mods == Mods::NONE);
        if enter || double {
            let cur = self.current_id();
            if cur == Some(self.palette) {
                ctx.post_command(CM_ADD, Info::None);
                ev.clear();
            } else if cur == Some(self.filter) {
                ctx.focus(self.palette);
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
