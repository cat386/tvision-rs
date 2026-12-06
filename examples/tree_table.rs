//! TreeTable: учебное дерево процессов, без чтения процессов ОС.
//! cargo run --example tree_table
//!
//! Стрелки вправо/влево в первой колонке раскрывают/сворачивают узлы.
//! Щелчок по треугольнику или двойной щелчок по имени — переключение.
//! Щелчок по заголовку — сортировка соседей; F2 — правка колонки данных.

use tvision::*;

fn nodes() -> Vec<TreeTableNode> {
    vec![
        TreeTableNode::new(&["Сборка проекта", "100", "12,5", "420"])
            .expanded(true)
            .child(TreeTableNode::new(&["cargo", "101", "2,1", "80"]).child(TreeTableNode::new(&["rustc", "102", "10,4", "340"]))),
        TreeTableNode::new(&["Браузер", "200", "4,5", "850"])
            .expanded(true)
            .child(TreeTableNode::new(&["Вкладка: документация", "201", "1,2", "250"]))
            .child(TreeTableNode::new(&["Вкладка: репозиторий", "202", "3,3", "400"])),
        TreeTableNode::new(&["Терминал", "300", "0,2", "35"]),
    ]
}

fn window() -> (Window, ViewId) {
    let mut window = Window::new(Rect::new(1, 1, 79, 22), "TreeTable: учебные процессы", 1);
    let vertical = window.standard_scroll_bar(true);
    let horizontal = window.standard_scroll_bar(false);
    let mut tree = TreeTable::new(Rect::new(1, 1, 77, 18), &["Процесс", "PID", "CPU, %", "Память, МБ"], nodes(), Some(vertical), Some(horizontal));
    tree.table.set_columns(vec![
        TableColumn::new(33),
        TableColumn::new(8).align(Align::Right),
        TableColumn::new(10).align(Align::Right),
        TableColumn::new(14).align(Align::Right),
    ]);
    tree.table.allow_edit = true;
    tree.table.multi_select = true;
    tree.table.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
    let id = window.add(tree);
    let mut help = StaticText::new(
        Rect::new(2, 18, 75, 20),
        "Первая колонка: ←/→, щелчок ▸. Заголовок: сортировка.\nКолонки данных: F2 — правка, Enter — сохранить, Esc — отменить.",
    );
    help.vs.grow_mode = gf::GROW_LO_Y | gf::GROW_HI_Y | gf::GROW_HI_X;
    window.add(help);
    window.select(id);
    (window, id)
}

fn main() -> std::io::Result<()> {
    locale::set_language(locale::Language::Ru);
    let menu = Menu::new().submenu("~Ф~айл", Menu::new().item_key("Выход", cm::QUIT, kb::ALT_X, "Alt-X"));
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt-X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(Some(menu), Some(status))?;
    app.insert_window(window().0);
    app.run(&mut tvision::program::NoHandler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_renders_columns_and_navigates_to_child() {
        let mut backend = tvision::platform::HeadlessBackend::new(80, 25);
        backend.esc_budget = 0;
        let mut app = Program::new(Box::new(backend), None, None);
        let (window, tree) = window();
        app.insert_window(window);
        app.focus(tree);
        app.redraw();
        assert!(app.screen_text().contains("CPU, %"));
        assert!(app.screen_text().contains("cargo"));
        assert!(!app.screen_text().contains("rustc"));
        app.put_event(Event::KeyDown(KeyEvent::new(Key::Right, Mods::NONE)));
        app.pump(&mut tvision::program::NoHandler);
        assert_eq!(app.find::<TreeTable>(tree).unwrap().cursor_path(), Some(vec![0, 0]));
        app.put_event(Event::KeyDown(KeyEvent::new(Key::Right, Mods::NONE)));
        app.pump(&mut tvision::program::NoHandler);
        assert!(app.screen_text().contains("rustc"));
    }
}
