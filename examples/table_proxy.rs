//! Фильтрация и сортировка без изменения порядка исходных данных.
//! cargo run --example table_proxy

use tvision::*;

const FILTER: u16 = 210;
const CLEAR_FILTER: u16 = 211;

struct App {
    model: SortFilterModel<VecTableModel>,
    table: ViewId,
    status: ViewId,
    query: String,
    seen: u64,
}

impl App {
    fn filter(&mut self, app: &mut Program, query: String) {
        let selected = app.find::<Table>(self.table).and_then(|table| self.model.map_to_source(table.cursor().0));
        self.query = query;
        if self.query.is_empty() {
            self.model.clear_filter();
        } else {
            let needle = self.query.to_lowercase();
            self.model.set_filter(move |source, row| source.cell(row, 0).to_lowercase().contains(&needle));
        }
        self.sync(app);
        if let Some(row) = selected.and_then(|row| self.model.map_from_source(row)) {
            if let Some(table) = app.find_mut::<Table>(self.table) {
                let col = table.cursor().1;
                table.set_cursor(row, col);
            }
        }
    }

    fn sync(&mut self, app: &mut Program) {
        let revision = self.model.revision();
        if revision == self.seen {
            return;
        }
        self.seen = revision;
        if let Some(table) = app.find_mut::<Table>(self.table) {
            table.refresh();
        }
        if let Some(status) = app.find_mut::<StaticText>(self.status) {
            let total = self.model.with_source(|source| source.row_count());
            status.text = format!("Строк: {} / {total}. Фильтр: {}", self.model.row_count(), self.query);
        }
    }
}

impl AppHandler for App {
    fn handle_event(&mut self, app: &mut Program, event: &mut Event) {
        match event.command() {
            Some(FILTER) => {
                if let Some(query) = input_box(app, "Фильтр по имени", "Содержит:", &self.query, 60) {
                    self.filter(app, query);
                }
            }
            Some(CLEAR_FILTER) => self.filter(app, String::new()),
            _ => return,
        }
        event.clear();
    }

    fn idle(&mut self, app: &mut Program) {
        self.sync(app);
    }
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu(
        "~Ф~айл",
        Menu::new().item_key("Фильтр", FILTER, kb::F3, "F3").item_key("Сбросить фильтр", CLEAR_FILTER, kb::f(4), "F4").separator().item_key(
            "Выход",
            cm::QUIT,
            kb::ALT_X,
            "Alt-X",
        ),
    );
    let status = vec![StatusDef::all(vec![
        StatusItem::new("~F3~ Фильтр", kb::F3, FILTER),
        StatusItem::new("~F4~ Сброс", kb::f(4), CLEAR_FILTER),
        StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT),
    ])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    let source = VecTableModel::new(
        &["Имя", "Возраст"],
        vec![
            vec!["Анна".into(), "30".into()],
            vec!["Борис".into(), "42".into()],
            vec!["Антон".into(), "25".into()],
            vec!["Вера".into(), "35".into()],
        ],
    )
    .editable(true);
    let model = SortFilterModel::new(source);
    let mut window = Window::new(Rect::new(1, 1, 77, 21), "Table: фильтрация и сортировка", 1);
    let v = window.standard_scroll_bar(true);
    let mut table = Table::new(Rect::new(1, 1, 75, 16), Box::new(model.clone()), Some(v), None).editable(true);
    table.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
    table.auto_width(10);
    let table = window.add(table);
    let mut text = StaticText::new(Rect::new(2, 17, 74, 19), "");
    text.vs.grow_mode = gf::GROW_LO_Y | gf::GROW_HI_Y | gf::GROW_HI_X;
    let status = window.add(text);
    window.select(table);
    app.insert_window(window);
    let mut handler = App { model, table, status, query: String::new(), seen: u64::MAX };
    handler.sync(&mut app);
    app.run(&mut handler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;

    #[test]
    fn filtering_preserves_source_cursor_and_updates_count() {
        let model = SortFilterModel::new(VecTableModel::new(&["Имя"], vec![vec!["Анна".into()], vec!["Борис".into()], vec!["Антон".into()]]));
        let mut backend = HeadlessBackend::new(80, 25);
        backend.esc_budget = 0;
        let mut app = Program::new(Box::new(backend), None, None);
        let mut window = Window::new(Rect::new(0, 0, 60, 16), "Test", 0);
        let table = window.add(Table::new(Rect::new(1, 1, 59, 12), Box::new(model.clone()), None, None));
        let status = window.add(StaticText::new(Rect::new(1, 13, 59, 14), ""));
        app.insert_window(window);
        app.find_mut::<Table>(table).unwrap().set_cursor(2, 0);
        let mut handler = App { model, table, status, query: String::new(), seen: u64::MAX };
        handler.filter(&mut app, "АН".into());
        assert_eq!(app.find::<Table>(table).unwrap().cursor().0, 1);
        assert!(app.find::<StaticText>(status).unwrap().text.starts_with("Строк: 2 / 3"));
        handler.filter(&mut app, String::new());
        assert_eq!(app.find::<Table>(table).unwrap().cursor().0, 2);
        app.redraw();
        assert!(app.screen_text().contains("Антон"));
    }
}
