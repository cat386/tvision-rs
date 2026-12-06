use tvision::*;

fn tree() -> TreeTable {
    TreeTable::new(
        Rect::new(0, 0, 60, 12),
        &["Name", "Size"],
        vec![
            TreeTableNode::new(&["z-root", "10"])
                .child(TreeTableNode::new(&["z-child", "20"]))
                .child(TreeTableNode::new(&["a-child", "2"]).child(TreeTableNode::new(&["grandchild", "1"]))),
            TreeTableNode::new(&["a-root", "2"]),
        ],
        None,
        None,
    )
}

#[test]
fn expansion_and_collapse_preserve_node_paths_and_cursor() {
    let mut tree = tree();
    assert_eq!(tree.table.model().row_count(), 2);
    assert!(tree.set_expanded(&[0], true));
    assert_eq!(tree.table.model().row_count(), 4);
    assert_eq!(tree.row_path(2), Some(vec![0, 1]));
    assert!(tree.set_expanded(&[0, 1], true));
    assert!(tree.select_path(&[0, 1, 0]));
    assert_eq!(tree.cursor_path(), Some(vec![0, 1, 0]));
    assert!(tree.set_expanded(&[0], false));
    assert_eq!(tree.cursor_path(), Some(vec![0]));
    assert!(!tree.select_path(&[0, 1]));
    assert!(!tree.set_expanded(&[99], true));
    assert!(!tree.set_expanded(&[1], true));
}

#[test]
fn sort_orders_siblings_without_changing_source_paths() {
    let mut tree = tree();
    tree.set_expanded(&[0], true);
    tree.set_expanded(&[0, 1], true);
    tree.select_path(&[0, 1]);
    assert!(tree.sort_by(1, true));
    assert_eq!((0..5).map(|row| tree.row_path(row).unwrap()).collect::<Vec<_>>(), vec![vec![1], vec![0], vec![0, 1], vec![0, 1, 0], vec![0, 0]]);
    assert_eq!(tree.cursor_path(), Some(vec![0, 1]));
    assert_eq!(tree.node(&[0]).unwrap().cells[0], "z-root");
    assert!(!tree.sort_by(99, true));
}

#[test]
fn arrow_keys_expand_descend_collapse_and_select_parent() {
    let mut tree = tree();
    tree.set_state(sf::FOCUSED, true);
    let mut ctx = Ctx::new();
    for (key, path) in [(Key::Right, vec![0]), (Key::Right, vec![0, 0]), (Key::Left, vec![0]), (Key::Left, vec![0])] {
        let mut event = Event::KeyDown(KeyEvent::new(key, Mods::NONE));
        tree.handle_event(&mut event, &mut ctx);
        assert!(event.is_nothing());
        assert_eq!(tree.cursor_path(), Some(path));
    }
    assert_eq!(tree.table.model().row_count(), 2);
}

#[test]
fn mouse_marker_click_and_double_click_do_not_toggle_twice() {
    let mut tree = tree();
    tree.set_state(sf::FOCUSED | sf::SELECTED, true);
    let mut ctx = Ctx::new();
    let mut mouse = MouseEvent { pos: Point::new(0, 2), buttons: 1, double: false, ..Default::default() };
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 4);
    mouse.double = true;
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 4);
    mouse.pos.x = 4; // двойной щелчок по тексту сворачивает узел
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 2);
}

#[test]
fn editing_data_column_keeps_cursor_on_same_sorted_node() {
    let mut tree = tree();
    tree.table.allow_edit = true;
    tree.set_state(sf::FOCUSED, true);
    tree.sort_by(1, true);
    tree.select_path(&[1]);
    tree.table.set_cursor(0, 1);
    let mut ctx = Ctx::new();
    tree.handle_event(&mut Event::Paste("30".into()), &mut ctx);
    tree.handle_event(&mut Event::KeyDown(kb::ENTER), &mut ctx);
    assert_eq!(tree.node(&[1]).unwrap().cells[1], "30");
    assert_eq!(tree.cursor_path(), Some(vec![1]));
    assert_eq!(tree.table.cursor().0, 1);
    assert!(!tree.table.model().editable(0, 0));
}

#[test]
fn headless_render_and_replacement_use_normal_table_columns() {
    let mut tree = tree();
    tree.table.set_columns(vec![TableColumn::new(25), TableColumn::new(10)]);
    tree.set_expanded(&[0], true);
    let id = tree.vs().id;
    let mut app = Program::new(Box::new(tvision::platform::HeadlessBackend::new(80, 25)), None, None);
    let mut window = Window::new(Rect::new(0, 0, 65, 16), "TreeTable", 0);
    window.add(tree);
    app.insert_window(window);
    app.redraw();
    let screen = app.screen_text();
    assert!(screen.contains("Name"));
    assert!(screen.contains("▾ z-root"));
    assert!(screen.contains("  ▸ a-child"));
    let tree = app.find_mut::<TreeTable>(id).unwrap();
    tree.set_roots(Vec::new());
    assert_eq!(tree.cursor_path(), None);
    assert_eq!(tree.row_path(0), None);
    assert_eq!(tree.table.model().row_count(), 0);
}

#[test]
fn selection_tracks_paths_and_hidden_descendants_are_removed() {
    let mut tree = tree();
    tree.set_expanded(&[0], true);
    tree.table.select_rows(&[1, 2]); // дети исходного корня 0
    tree.sort_by(1, true);
    let selected: Vec<_> = tree.table.selected_rows().into_iter().map(|row| tree.row_path(row).unwrap()).collect();
    assert_eq!(selected, vec![vec![0, 1], vec![0, 0]]);
    tree.set_expanded(&[0], false);
    assert!(tree.table.selected_rows().is_empty());
}

#[test]
fn header_sort_keeps_cursor_and_editing_on_blur_keeps_node() {
    let mut tree = tree();
    tree.table.set_columns(vec![TableColumn::new(20), TableColumn::new(10)]);
    tree.select_path(&[1]);
    tree.set_state(sf::FOCUSED | sf::SELECTED, true);
    let mut ctx = Ctx::new();
    let click = MouseEvent { pos: Point::new(23, 0), buttons: 1, ..Default::default() };
    tree.handle_event(&mut Event::MouseDown(click), &mut ctx);
    assert_eq!(tree.cursor_path(), Some(vec![1]));
    assert_eq!(tree.table.cursor().0, 0);
    tree.table.allow_edit = true;
    tree.table.set_cursor(0, 1);
    tree.handle_event(&mut Event::Paste("30".into()), &mut ctx);
    tree.set_state(sf::FOCUSED, false);
    assert_eq!(tree.node(&[1]).unwrap().cells[1], "30");
    assert_eq!(tree.cursor_path(), Some(vec![1]));
    assert_eq!(tree.table.cursor().0, 1);
    assert!(!tree.table.model_mut().set_cell(0, 0, "bad"));
}

#[test]
fn scrollbar_follows_rows_after_collapsing_a_scrolled_tree() {
    let root = TreeTableNode {
        cells: vec!["Root".into()],
        children: (0..30).map(|i| TreeTableNode::new(&[&format!("Child {i}")])).collect(),
        expanded: true,
    };
    let mut backend = tvision::platform::HeadlessBackend::new(80, 25);
    backend.esc_budget = 0;
    let mut app = Program::new(Box::new(backend), None, None);
    let mut window = Window::new(Rect::new(0, 0, 60, 16), "Test", 0);
    let scrollbar = window.add(ScrollBar::new(Rect::new(58, 1, 59, 14)));
    let tree = window.add(TreeTable::new(Rect::new(1, 1, 58, 14), &["Name"], vec![root], Some(scrollbar), None));
    app.insert_window(window);
    app.focus(tree);
    app.put_event(Event::KeyDown(KeyEvent::new(Key::End, Mods::CTRL)));
    app.pump(&mut tvision::program::NoHandler);
    assert_eq!(app.find::<TreeTable>(tree).unwrap().cursor_path(), Some(vec![0, 29]));
    assert_eq!(app.find::<ScrollBar>(scrollbar).unwrap().value, 30);
    app.find_mut::<TreeTable>(tree).unwrap().set_expanded(&[0], false);
    app.put_event(Event::KeyDown(KeyEvent::new(Key::Left, Mods::NONE)));
    app.pump(&mut tvision::program::NoHandler);
    let scrollbar = app.find::<ScrollBar>(scrollbar).unwrap();
    assert_eq!((scrollbar.value, scrollbar.max), (0, 0));
}

#[test]
fn empty_headers_and_invalid_paths_are_safe() {
    let mut tree = TreeTable::new(Rect::new(0, 0, 20, 6), &[], vec![TreeTableNode::default()], None, None);
    assert_eq!(tree.table.model().col_count(), 1);
    assert_eq!(tree.table.model().cell(0, 0), "  ");
    assert_eq!(tree.table.model().cell(0, 1), "");
    assert_eq!(tree.table.model().cell(99, 0), "");
    assert!(tree.node(&[]).is_none());
    assert!(!tree.set_expanded(&[], true));
    assert!(!tree.select_path(&[99]));
    tree.set_roots(Vec::new());
    assert!(!tree.select_path(&[0]));
    assert_eq!(tree.cursor_path(), None);
}

#[test]
fn marker_hit_uses_updated_bounds_and_other_columns_do_not_expand() {
    let mut tree = tree();
    tree.table.set_columns(vec![TableColumn::new(8), TableColumn::new(10)]);
    tree.change_bounds(Rect::new(10, 5, 70, 17));
    tree.set_state(sf::FOCUSED | sf::SELECTED, true);
    let mut ctx = Ctx::new();
    let mut mouse = MouseEvent { pos: Point::new(21, 7), buttons: 1, double: true, ..Default::default() };
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 2);
    tree.change_bounds(Rect::new(20, 8, 90, 25));
    mouse.pos = Point::new(20, 10);
    mouse.double = false;
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 4);
    mouse.buttons = 2;
    tree.handle_event(&mut Event::MouseDown(mouse), &mut ctx);
    assert_eq!(tree.table.model().row_count(), 4);
}
