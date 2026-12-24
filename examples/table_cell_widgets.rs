//! cargo run --example table_cell_widgets
//! Щелчок или F2 — правка, Enter — сохранить, Esc — отменить.
//! Space переключает флажок в колонке «Готово». Ctrl+End — последняя строка.
//! В последнем столбце Tab перемещает фокус между флажком, полем и кнопкой.
//! F2 или двойной щелчок открывает редактор даты, цвета, статуса или файла.
//! F4 открывает подробности. Ctrl+PgUp/PgDn меняют вкладку, Esc закрывает панель.

use std::collections::BTreeMap;
use tvision::layout::{item, HBox};
use tvision::*;

#[derive(Default)]
struct Tasks {
    text: BTreeMap<(usize, usize), String>,
    checks: BTreeMap<(usize, usize), bool>,
}

impl TableModel for Tasks {
    fn row_count(&self) -> usize {
        100_000
    }

    fn col_count(&self) -> usize {
        11
    }

    fn cell(&self, row: usize, col: usize) -> String {
        match col {
            0 | 1 => self.text.get(&(row, col)).cloned().unwrap_or_else(|| if col == 0 { format!("Задача {}", row + 1) } else { String::new() }),
            4 => self.text.get(&(row, col)).cloned().unwrap_or_else(|| "1".into()),
            5 => self.text.get(&(row, col)).cloned().unwrap_or_else(|| "[ ] ".into()),
            6..=9 => self.text.get(&(row, col)).cloned().unwrap_or_else(|| {
                match col {
                    6 => "2026-12-01",
                    7 => "7",
                    8 => "Новая",
                    _ => "",
                }
                .into()
            }),
            10 => format!("Запись {}\nЛокальные данные", row + 1),
            _ => if self.checked(row, col) == Some(true) { "Да" } else { "Нет" }.into(),
        }
    }

    fn editable(&self, _row: usize, col: usize) -> bool {
        col < 10
    }

    fn set_cell(&mut self, row: usize, col: usize, value: &str) -> bool {
        if col >= 10 || matches!(col, 2 | 3) || value == "!" || (col == 4 && value == "3") || (col == 5 && value.get(4..) == Some("!")) {
            return false;
        }
        self.text.insert((row, col), value.to_owned());
        true
    }

    fn checked(&self, row: usize, col: usize) -> Option<bool> {
        matches!(col, 2 | 3).then(|| self.checks.get(&(row, col)).copied().unwrap_or(false))
    }

    fn set_checked(&mut self, row: usize, col: usize, checked: bool) -> bool {
        if !matches!(col, 2 | 3) {
            return false;
        }
        self.checks.insert((row, col), checked);
        true
    }
}

struct Quantity;
impl CellValueAdapter for Quantity {
    fn load(&self, model: &dyn TableModel, row: usize, col: usize) -> Option<Value> {
        model.cell(row, col).parse().ok().map(Value::Int)
    }

    fn store(&self, model: &mut dyn TableModel, row: usize, col: usize, value: &Value) -> bool {
        value.as_int().is_some_and(|number| model.set_cell(row, col, &number.to_string()))
    }
}

struct TaskDetails;

impl CellValueAdapter for TaskDetails {
    fn load(&self, model: &dyn TableModel, row: usize, col: usize) -> Option<Value> {
        let value = model.cell(row, col);
        let (mark, text) = value.split_at_checked(4)?;
        Some(Value::List(vec![Value::U32(u32::from(mark == "[x] ")), Value::Str(text.into())]))
    }

    fn store(&self, model: &mut dyn TableModel, row: usize, col: usize, value: &Value) -> bool {
        let Some([Value::U32(checked), Value::Str(text)]) = value.as_list() else { return false };
        let mark = if *checked != 0 { 'x' } else { ' ' };
        model.set_cell(row, col, &format!("[{mark}] {text}"))
    }
}

fn details(bounds: Rect) -> Group {
    let mut group = Group::new(bounds);
    let check = group.add(CheckBoxes::check_boxes(Rect::default(), &[""]));
    let input = group.add(InputLine::new(Rect::default(), 80));
    let apply = group.add(Button::new(Rect::default(), "Применить", cm::TABLE_APPLY_EDIT, bf::COMPACT));
    group
        .set_layout(HBox::new().spacing(1).add(item(check).fixed_width(3)).add(item(input).min_width(3).stretch(1)).add(item(apply).fixed_width(10)));
    group
}

fn page_scrollbars(page: &mut Group) -> (Rect, ViewId, ViewId) {
    let size = page.vs.size;
    let x = (size.x - 1).max(0);
    let y = (size.y - 1).max(0);
    let vertical = page.add(ScrollBar::new(Rect::new(x, 0, size.x, y)));
    let horizontal = page.add(ScrollBar::new(Rect::new(0, y, x, size.y)));
    (Rect::new(0, 0, x, y), horizontal, vertical)
}

fn row_details(model: &dyn TableModel, row: usize, _col: usize, bounds: Rect) -> Box<dyn View> {
    let summary = model.cell(row, 10);
    let note = model.cell(row, 1);
    let task = model.cell(row, 0);
    let mut dialog = Dialog::new(bounds, &format!("Подробности записи {}", row + 1));
    let mut tabs = TabView::new(dialog.win.interior());
    let memo_tab = tabs.add_tab("~З~аметка");
    let diff_tab = tabs.add_tab("~С~равнение");
    let tree_tab = tabs.add_tab("~Д~ерево");
    let page = tabs.page_mut(memo_tab);
    let (area, horizontal, vertical) = page_scrollbars(page);
    let mut memo = Memo::new(area, Some(horizontal), Some(vertical));
    memo.editor.set_text(&format!("{task}\n{summary}\n\n{note}"));
    memo.editor.set_read_only(true);
    page.add(memo);

    let page = tabs.page_mut(diff_tab);
    let (area, horizontal, vertical) = page_scrollbars(page);
    page.add(DiffView::new(area, &format!("Задача {}\n", row + 1), &format!("{task}\n{note}"), Some(horizontal), Some(vertical)));

    let page = tabs.page_mut(tree_tab);
    let (area, horizontal, vertical) = page_scrollbars(page);
    let root = TreeNode::new(&task)
        .expanded(true)
        .child(TreeNode::new("Состояние").expanded(true).child(TreeNode::new(&model.cell(row, 8))))
        .child(TreeNode::new("Путь").child(TreeNode::new(&model.cell(row, 9))));
    page.add(TreeView::new(area, vec![root], Some(vertical), Some(horizontal)));
    dialog.add(tabs);
    Box::new(dialog)
}

fn window(bounds: Rect) -> (Window, ViewId) {
    use CellDisplay::{Always, OnEdit};
    use CellEditor::{CheckBox, InputLine};
    let mut window = Window::new(bounds, "Виджеты в ячейках таблицы", 1);
    let vertical = window.standard_scroll_bar(true);
    let horizontal = window.standard_scroll_bar(false);
    let table = Table::new(window.interior(), Box::<Tasks>::default(), Some(vertical), Some(horizontal))
        .editable(true)
        .row_numbers(true)
        .with_row_height(2)
        .with_details_panel(row_details)
        .with_columns(vec![
            TableColumn::new(22).title("Задача").with_cell_editor(InputLine { max_len: 80 }, Always),
            TableColumn::new(22).title("Заметка (F2)").with_cell_editor(InputLine { max_len: 80 }, OnEdit),
            TableColumn::new(10).title("Готово").with_cell_editor(CheckBox, Always),
            TableColumn::new(12).title("Проверено").with_cell_editor(CheckBox, OnEdit),
            TableColumn::new(12).title("Кол-во (F2)"),
            TableColumn::new(28).title("Флажок, текст, кнопка"),
            TableColumn::new(13).title("Дата (F2)"),
            TableColumn::new(12).title("Цвет (F2)"),
            TableColumn::new(15).title("Статус (F2)"),
            TableColumn::new(22).title("Файл (F2)"),
            TableColumn::new(25).title("Сводка (F4)"),
        ])
        .with_editor_factory(4, OnEdit, |bounds| Box::new(SpinBox::new(bounds, 0, 99)), Quantity)
        .with_cell_group(5, Always, details, TaskDetails)
        .with_popup_editor(6, PopupEditor::Date)
        .with_popup_editor(7, PopupEditor::Color)
        .with_popup_editor(8, PopupEditor::List(vec!["Новая".into(), "В работе".into(), "Готова".into()]))
        .with_popup_editor(9, PopupEditor::Path { wildcard: "*".into() });
    let id = window.add(table);
    (window, id)
}

fn main() -> std::io::Result<()> {
    let status = vec![StatusDef::all(vec![StatusItem::new("~Alt+X~ Выход", kb::ALT_X, cm::QUIT)])];
    let mut app = Program::with_terminal(None, Some(status))?;
    let bounds = app.desktop().group.vs.extent();
    app.insert_window(window(bounds).0);
    app.run(&mut program::NoHandler);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::{HeadlessBackend, RawEvent};

    #[test]
    fn details_scrolls_switches_tabs_and_returns_focus_to_the_table() {
        use std::{cell::RefCell, rc::Rc, time::Duration};
        use tvision::platform::Backend;

        struct Frames {
            input: HeadlessBackend,
            panels: Rc<RefCell<Vec<String>>>,
        }
        impl Backend for Frames {
            fn size(&self) -> Point {
                self.input.size()
            }
            fn read(&mut self, timeout: Duration) -> Option<RawEvent> {
                self.input.read(timeout)
            }
            fn flush(&mut self, screen: &ScreenBuffer, _cursor: Option<Point>, _insert: bool) {
                let text = screen.to_text();
                if text.contains("Подробности записи 2") {
                    self.panels.borrow_mut().push(text);
                }
            }
        }

        let panels = Rc::new(RefCell::new(Vec::new()));
        let mut app = Program::new(Box::new(Frames { input: HeadlessBackend::new(100, 25), panels: panels.clone() }), None, None);
        let (window, id) = window(Rect::new(0, 0, 100, 23));
        app.insert_window(window);
        let table = app.find_mut::<Table>(id).unwrap();
        table.set_cursor(1, 0);
        table.model_mut().set_cell(1, 0, "Исправленная задача");
        let note = (1..=70).map(|i| format!("строка заметки {i}\n")).collect::<String>();
        table.model_mut().set_cell(1, 1, &note);
        for key in
            [kb::f(4), KeyEvent::new(Key::End, Mods::CTRL), KeyEvent::new(Key::PgDn, Mods::CTRL), KeyEvent::new(Key::PgDn, Mods::CTRL), kb::ESC]
        {
            app.put_event(Event::KeyDown(key));
        }
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert!(table.vs.is_focused());
        assert_eq!(table.cursor(), (1, 0));
        app.handle(Event::KeyDown(kb::key(Key::Down)), Some(&mut program::NoHandler));
        assert_eq!(app.find::<Table>(id).unwrap().cursor(), (2, 0));
        let panels = panels.borrow();
        assert!(panels.iter().any(|frame| frame.contains("строка заметки 70")));
        assert!(panels.iter().any(|frame| frame.contains("Исправленная задача") && frame.contains("Задача 2")));
        assert!(panels.iter().any(|frame| frame.contains("Состояние") && frame.contains("Новая")));
    }

    #[test]
    fn popups_apply_or_cancel_and_return_focus_at_the_table_edge() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(80, 25)), None, None);
        let (window, id) = window(Rect::new(0, 0, 80, 23));
        app.insert_window(window);
        for (col, key, expected) in [(6, Key::Right, "2026-12-02"), (7, Key::Right, "8"), (8, Key::Down, "В работе")] {
            app.find_mut::<Table>(id).unwrap().set_cursor(99_999, col);
            for key in [Key::F(2), key, Key::Enter] {
                app.put_event(Event::KeyDown(kb::key(key)));
            }
            app.pump(&mut program::NoHandler);
            let table = app.find::<Table>(id).unwrap();
            assert_eq!(table.model().cell(99_999, col), expected, "column {col}");
            assert_eq!(table.cursor(), (99_999, col));
            assert!(table.vs.is_focused());

            for key in [Key::F(2), key, Key::Esc] {
                app.put_event(Event::KeyDown(kb::key(key)));
            }
            app.pump(&mut program::NoHandler);
            let table = app.find::<Table>(id).unwrap();
            assert_eq!(table.model().cell(99_999, col), expected);
            assert!(table.vs.is_focused());
        }
    }

    #[test]
    fn file_popup_can_cancel_and_accept_a_path() {
        let mut app = Program::new(Box::new(HeadlessBackend::new(100, 28)), None, None);
        let (window, id) = window(Rect::new(0, 0, 100, 26));
        app.insert_window(window);
        app.find_mut::<Table>(id).unwrap().set_cursor(0, 9);
        for key in [Key::F(2), Key::Esc] {
            app.put_event(Event::KeyDown(kb::key(key)));
        }
        app.pump(&mut program::NoHandler);
        assert_eq!(app.find::<Table>(id).unwrap().model().cell(0, 9), "");
        assert!(app.find::<Table>(id).unwrap().vs.is_focused());

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        app.put_event(Event::KeyDown(kb::F2));
        app.put_event(Event::Paste(path.to_str().unwrap().into()));
        app.put_event(Event::KeyDown(kb::ENTER));
        app.put_event(Event::KeyDown(kb::ESC));
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(std::path::Path::new(&table.model().cell(0, 9)), path);
        assert!(table.vs.is_focused());
    }

    fn details_app() -> (Program, ViewId) {
        let mut app = Program::new(Box::new(HeadlessBackend::new(132, 24)), None, None);
        let (window, id) = window(Rect::new(0, 0, 132, 22));
        app.insert_window(window);
        app.find_mut::<Table>(id).unwrap().set_cursor(0, 5);
        app.put_event(Event::KeyDown(kb::F2));
        app.pump(&mut program::NoHandler);
        (app, id)
    }

    #[test]
    fn compound_keyboard_focus_applies_one_value_and_escape_discards_draft() {
        let (mut app, id) = details_app();
        let space = Key::Char(' ');
        for event in [
            Event::KeyDown(kb::key(space)),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::Paste("текст".into()),
            Event::KeyDown(kb::key(Key::BackTab)),
            Event::KeyDown(kb::key(space)),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::KeyDown(kb::key(space)),
        ] {
            app.put_event(event);
        }
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 5), "[ ] текст");
        assert!(!table.is_editing());

        for key in [Key::F(2), space, Key::Esc] {
            app.put_event(Event::KeyDown(kb::key(key)));
        }
        app.pump(&mut program::NoHandler);
        assert_eq!(app.find::<Table>(id).unwrap().model().cell(0, 5), "[ ] текст");
    }

    #[test]
    fn compound_mouse_focus_and_button_apply() {
        let (mut app, id) = details_app();
        app.redraw();
        let (x, y) = (0..24)
            .find_map(|y| {
                let row = app.screen().line_text(y);
                let offset = row.find("Применить")?;
                Some((tvision::text::str_width(&row[..offset]) as i32, y as i32))
            })
            .expect("compact button is visible");
        let click = |app: &mut Program, x| {
            let mouse = MouseEvent { pos: Point::new(x, y), buttons: tvision::event::MB_LEFT, ..Default::default() };
            app.put_event(Event::MouseDown(mouse));
            app.put_event(Event::MouseUp(mouse));
        };
        click(&mut app, x - 4);
        app.put_event(Event::Paste("мышь".into()));
        click(&mut app, x + 1);
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 5), "[ ] мышь");
        assert!(!table.is_editing());
    }

    #[test]
    fn compound_rejection_keeps_the_whole_draft_until_tab_can_commit() {
        let (mut app, id) = details_app();
        for event in [
            Event::KeyDown(kb::key(Key::Char(' '))),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::Paste("!".into()),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::KeyDown(kb::key(Key::Tab)),
        ] {
            app.put_event(event);
        }
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert!(table.is_editing());
        assert_eq!(table.model().cell(0, 5), "[ ] ");
        for event in [
            Event::KeyDown(kb::key(Key::BackTab)),
            Event::Paste("исправлено".into()),
            Event::KeyDown(kb::key(Key::Tab)),
            Event::KeyDown(kb::key(Key::Tab)),
        ] {
            app.put_event(event);
        }
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 5), "[x] исправлено");
        assert!(!table.is_editing());
    }

    #[test]
    fn edits_with_widgets_in_both_display_modes() {
        let mut backend = HeadlessBackend::new(80, 24);
        for event in [
            RawEvent::Key(kb::key(Key::Char('!'))),
            RawEvent::Key(kb::ENTER),
            RawEvent::Key(kb::ESC),
            RawEvent::Key(kb::F2),
            RawEvent::Paste("е\u{301}🙂".into()),
            RawEvent::Key(kb::ENTER),
            RawEvent::Key(kb::key(Key::Right)),
            RawEvent::Key(kb::F2),
            RawEvent::Paste("Заметка".into()),
            RawEvent::Key(kb::ENTER),
            RawEvent::Key(kb::key(Key::Right)),
            RawEvent::Key(kb::key(Key::Char(' '))),
            RawEvent::Key(kb::key(Key::Right)),
            RawEvent::Key(kb::F2),
            RawEvent::Key(kb::key(Key::Char(' '))),
            RawEvent::Key(kb::ESC),
            RawEvent::Key(kb::F2),
            RawEvent::Key(kb::key(Key::Char(' '))),
            RawEvent::Key(kb::ENTER),
            RawEvent::Key(KeyEvent::new(Key::End, Mods::CTRL)),
        ] {
            backend.input.push_back(event);
        }
        let mut app = Program::new(Box::new(backend), None, None);
        let (window, id) = window(Rect::new(0, 0, 80, 22));
        app.insert_window(window);
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 0), "е\u{301}🙂");
        assert_eq!(table.model().cell(0, 1), "Заметка");
        assert_eq!(table.model().checked(0, 2), Some(true));
        assert_eq!(table.model().checked(0, 3), Some(true));
        assert_eq!(table.cursor().0, 99_999);
    }

    #[test]
    fn rejects_invalid_input_and_keeps_editor_open() {
        let mut backend = HeadlessBackend::new(80, 24);
        backend.push_key(kb::key(Key::Char('!')));
        backend.push_key(kb::ENTER);
        backend.push_key(kb::key(Key::Tab));
        backend.input.push_back(RawEvent::Mouse { pos: Point::new(12, 5), buttons: 0, mods: Mods::NONE, wheel: 1 });
        let mut app = Program::new(Box::new(backend), None, None);
        let (window, id) = window(Rect::new(0, 0, 80, 22));
        app.insert_window(window);
        app.pump(&mut program::NoHandler);
        app.redraw();
        let table = app.find::<Table>(id).unwrap();
        assert!(table.is_editing());
        assert_eq!(table.cursor(), (0, 0));
        assert_eq!(table.model().cell(0, 0), "Задача 1");
        assert!(app.screen_text().contains('!'));
    }

    #[test]
    fn spinbox_factory_commits_typed_values_and_preserves_a_rejected_draft() {
        let mut backend = HeadlessBackend::new(100, 24);
        for key in [Key::F(2), Key::Up, Key::Esc, Key::F(2), Key::Up, Key::Enter, Key::F(2), Key::Up, Key::Enter] {
            backend.push_key(kb::key(key));
        }
        let mut app = Program::new(Box::new(backend), None, None);
        let (window, id) = window(Rect::new(0, 0, 100, 22));
        app.insert_window(window);
        app.find_mut::<Table>(id).unwrap().set_cursor(0, 4);
        app.pump(&mut program::NoHandler);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 4), "2");
        assert!(table.is_editing());
        app.handle(Event::KeyDown(kb::key(Key::Down)), None);
        app.handle(Event::KeyDown(kb::ENTER), None);
        let table = app.find::<Table>(id).unwrap();
        assert_eq!(table.model().cell(0, 4), "2");
        assert!(!table.is_editing());
    }

    #[test]
    fn checkbox_updates_the_source_row_of_a_filtered_model() {
        let mut model = SortFilterModel::new(Tasks::default());
        model.set_filter(|_, row| row == 50_000);
        assert_eq!(model.checked(0, 2), Some(false));
        assert!(model.set_checked(0, 2, true));
        assert_eq!(model.with_source(|tasks| tasks.checked(50_000, 2)), Some(true));
        assert_eq!(model.with_source(|tasks| tasks.checked(0, 2)), Some(false));
    }
}
