//! Инспектор свойств: `PropertyGrid`, `Toolbar`, `SpinBox` и мастер.
//!
//! Запуск: `cargo run --example propgrid`
//!
//! Окно в духе TV Studio: панель команд сверху, сетка «имя — значение»,
//! счётчик копий слева от сетки. Сообщения от виджетов показываются внизу.
//!
//! * F2 — открыть инспектор (если закрыли);
//! * мастер — пункт панели «~М~астер» или меню «Файл → Мастер…»;
//! * монохромный атрибут — «~Ц~вет» на панели;
//! * Alt+X — выход.

use tvision::*;

const CM_INSPECTOR: u16 = 100;
const CM_WIZARD: u16 = 101;
const CM_MONO: u16 = 102;
const CM_APPLY: u16 = 103;

struct Model {
    title: String,
    visible: bool,
    copies: i64,
    theme: usize,
}

impl Default for Model {
    fn default() -> Self {
        Model { title: "Документ без имени".into(), visible: true, copies: 1, theme: 0 }
    }
}

impl Model {
    fn to_properties(&self) -> Vec<Property> {
        vec![
            Property::text("title", &self.title),
            Property::boolean("visible", self.visible),
            Property::enum_choice("theme", &["Classic", "Modern", "High contrast"], self.theme),
            Property::read_only("copies", &self.copies.to_string()),
            Property::enum_choice("rating", &["1", "2", "3", "4", "5"], 3),
        ]
    }

    fn apply_grid(&mut self, grid: &PropertyGrid) {
        if let Some(t) = grid.value("title") {
            self.title = t.into();
        }
        if let Some(v) = grid.value("visible") {
            self.visible = v == "1";
        }
        if let Some(v) = grid.value("theme").and_then(|s| s.parse().ok()) {
            self.theme = v;
        }
    }
}

struct StatusLine {
    vs: ViewState,
    text: String,
}

impl StatusLine {
    fn new(bounds: Rect) -> Self {
        StatusLine { vs: ViewState::new(bounds), text: "—".into() }
    }

    fn set(&mut self, s: &str) {
        self.text = s.into();
    }
}

impl View for StatusLine {
    tvision::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let a = dc.color(1);
        dc.fill(self.vs.extent(), ' ', a);
        dc.write_str(0, 0, &format!("Событие: {}", self.text), a);
    }

    fn palette(&self) -> &'static [u8] {
        color::palettes::STATIC_TEXT
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        let Some(m) = ev.broadcast() else { return };
        self.text = match (m.command, &m.info) {
            (cm::PROPGRID_VALUE_CHANGED, Info::Text { text, .. }) => format!("свойство «{text}»"),
            (cm::SPINBOX_CHANGED, Info::Progress { value, .. }) => format!("копий: {value}"),
            _ => return,
        };
    }
}

struct Ids {
    window: ViewId,
    grid: ViewId,
    copies: ViewId,
    status: ViewId,
}

fn props_from_model(m: &Model) -> Vec<Property> {
    m.to_properties()
}

fn inspector(m: &Model) -> (Window, Ids) {
    let mut w = Window::new(Rect::new(8, 3, 70, 20), "Инспектор", 1);
    w.add(
        Toolbar::new(Rect::new(1, 1, 68, 2)).with_items(vec![
            ToolbarItem::new("~М~астер", CM_WIZARD),
            ToolbarItem::separator(),
            ToolbarItem::new("~Ц~вет", CM_MONO),
            ToolbarItem::separator(),
            ToolbarItem::new("~П~рименить", CM_APPLY),
        ]),
    );
    w.add(Label::new(Rect::new(1, 3, 12, 4), "~К~опий:", None));
    let copies = w.add(SpinBox::new(Rect::new(13, 3, 22, 4), 1, 99).with_value(m.copies));
    w.add(StaticText::new(Rect::new(24, 3, 68, 4), "▲/▼ или ↑/↓ — число копий (обновляет только поле «copies» в сетке)"));
    let mut grid = PropertyGrid::new(Rect::new(1, 5, 68, 15));
    grid.set_properties(props_from_model(m));
    let grid_id = w.add(grid);
    let status = w.add(StatusLine::new(Rect::new(1, 16, 68, 17)));
    let ids = Ids { window: w.id(), grid: grid_id, copies, status };
    (w, ids)
}

struct App {
    model: Model,
    ids: Option<Ids>,
}

impl App {
    fn sync_spin_to_model(&mut self, app: &mut Program) {
        if let Some(ids) = &self.ids {
            if let Some(s) = app.find_mut::<SpinBox>(ids.copies) {
                s.set_value(self.model.copies);
            }
        }
    }

    fn sync_grid_from_model(&mut self, app: &mut Program) {
        if let Some(ids) = &self.ids {
            if let Some(g) = app.find_mut::<PropertyGrid>(ids.grid) {
                g.set_properties(props_from_model(&self.model));
            }
        }
    }

    fn open(&mut self, app: &mut Program) {
        let (win, ids) = inspector(&self.model);
        app.insert_window(win);
        self.ids = Some(ids);
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, ev: &mut Event) {
        if let Some(m) = ev.broadcast() {
            if m.command == cm::PROPGRID_VALUE_CHANGED {
                if let Some((grid_id, status_id)) = self.ids.as_ref().map(|i| (i.grid, i.status)) {
                    if let Info::Text { id, .. } = m.info {
                        if id == grid_id {
                            if let Some(g) = app.find::<PropertyGrid>(grid_id) {
                                self.model.apply_grid(g);
                            }
                            self.sync_grid_from_model(app);
                            if let Some(s) = app.find_mut::<StatusLine>(status_id) {
                                s.set("свойство изменено");
                            }
                        }
                    }
                }
            }
            if m.command == cm::SPINBOX_CHANGED {
                if let Some(ids) = &self.ids {
                    if let Info::Progress { id, value } = m.info {
                        if id == ids.copies {
                            self.model.copies = value;
                            self.sync_grid_from_model(app);
                        }
                    }
                }
            }
        }

        let Some(c) = ev.command() else { return };
        match c {
            CM_INSPECTOR => {
                if let Some(ids) = &self.ids {
                    if app.group.view(ids.window).is_some() {
                        app.focus(ids.window);
                        return;
                    }
                }
                self.open(app);
                ev.clear();
            }
            CM_WIZARD => {
                let mut wiz = WizardDialog::new("Настройка документа", 50, 14);
                let p0 = wiz.add_step("~1~. Имя");
                wiz.page_mut(p0).add(StaticText::new(
                    Rect::new(1, 1, 44, 3),
                    "На втором шаге — флажок «публиковать сразу».",
                ));
                let p1 = wiz.add_step("~2~. Публикация");
                wiz.page_mut(p1).add(StaticText::new(Rect::new(1, 1, 44, 4), "[ ] Публиковать сразу — включите вручную в сетке."));
                let (cmd, _w) = app.exec_dialog(wiz);
                if cmd == cm::OK {
                    self.model.title = "Новый документ".into();
                    self.model.visible = true;
                    self.sync_grid_from_model(app);
                    self.sync_spin_to_model(app);
                    if let Some(ids) = &self.ids {
                        if let Some(s) = app.find_mut::<StatusLine>(ids.status) {
                            s.set("мастер завершён");
                        }
                    }
                }
                ev.clear();
            }
            CM_MONO => {
                let (cmd, d) = app.exec_dialog(MonoColorDialog::new(0x77));
                if cmd == cm::OK {
                    let msg = format!("монохром 0x{:02X}", d.attr());
                    if let Some(ids) = &self.ids {
                        if let Some(s) = app.find_mut::<StatusLine>(ids.status) {
                            s.set(&msg);
                        }
                    }
                }
                ev.clear();
            }
            CM_APPLY => {
                let status = self.ids.as_ref().map(|i| i.status);
                if let Some(ids) = &self.ids {
                    if let Some(g) = app.find::<PropertyGrid>(ids.grid) {
                        self.model.apply_grid(g);
                    }
                }
                self.sync_spin_to_model(app);
                if let Some(id) = status {
                    if let Some(s) = app.find_mut::<StatusLine>(id) {
                        s.set("модель обновлена из сетки");
                    }
                }
                ev.clear();
            }
            _ => {}
        }
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~Ф~айл",
        Menu::new()
            .item_key("~И~нспектор", CM_INSPECTOR, kb::f(2), "F2")
            .item("~М~астер…", CM_WIZARD)
            .separator()
            .item_key("В~ы~ход", cm::QUIT, kb::ALT_X, "Alt+X"),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F2~ Инспектор", kb::f(2), CM_INSPECTOR),
        StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT),
        StatusItem::new("", kb::F10, cm::MENU),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    let mut handler = App { model: Model::default(), ids: None };
    handler.open(&mut app);
    app.run(&mut handler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn inspector_draws() {
        locale::set_language(locale::Language::Ru);
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let mut h = App { model: Model::default(), ids: None };
        h.open(&mut app);
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains("Инспектор") && (s.contains("Property") || s.contains("Свойство")), "{s}");
        assert!(s.contains('▲'), "{s}");
    }

    #[test]
    fn spin_updates_readonly_field() {
        locale::set_language(locale::Language::Ru);
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let mut h = App { model: Model::default(), ids: None };
        h.open(&mut app);
        let (copies, grid) = {
            let ids = h.ids.as_ref().unwrap();
            (ids.copies, ids.grid)
        };
        app.handle(
            Event::Broadcast(Message::with(cm::SPINBOX_CHANGED, Info::Progress { id: copies, value: 2 })),
            Some(&mut h),
        );
        assert_eq!(h.model.copies, 2);
        let g = app.find::<PropertyGrid>(grid).unwrap();
        assert_eq!(g.value("copies"), Some("2"));
    }
}