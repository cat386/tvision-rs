//! Тесты таблицы.

use crate::geometry::Rect;

use super::column::TableColumn;
use super::grid::Table;
use super::model::{column_letters, FnTableModel, TableModel, VecTableModel};

fn people() -> VecTableModel {
    VecTableModel::new(
        &["Имя", "Город", "Возраст"],
        vec![
            vec!["Иван".into(), "Тверь".into(), "30".into()],
            vec!["Анна".into(), "Москва".into(), "25".into()],
            vec!["Пётр".into(), "Казань".into(), "100".into()],
        ],
    )
}

#[test]
fn letters() {
    assert_eq!(column_letters(0), "A");
    assert_eq!(column_letters(25), "Z");
    assert_eq!(column_letters(26), "AA");
    assert_eq!(column_letters(27), "AB");
    assert_eq!(column_letters(701), "ZZ");
    assert_eq!(column_letters(702), "AAA");
}

#[test]
fn natural_sort() {
    let mut m = people();
    m.sort(2, true);
    let ages: Vec<String> = (0..3).map(|r| m.cell(r, 2)).collect();
    assert_eq!(ages, ["25", "30", "100"]); // числа — как числа, а не как текст
    m.sort(0, false);
    assert_eq!(m.cell(0, 0), "Пётр");
}

#[test]
fn huge_virtual_model() {
    // Миллион строк × тысяча столбцов: таблица спрашивает только видимое.
    let m = FnTableModel::new(1_000_000, 1000, |r, c| format!("{}:{}", r, c));
    let mut t = Table::new(Rect::new(0, 0, 60, 20), Box::new(m), None, None);
    t.set_cursor(999_999, 999);
    assert_eq!(t.cursor(), (999_999, 999));
    assert!(t.top_row > 999_000);
    assert!(t.layout().iter().any(|s| s.vis == 999));
}

#[test]
fn tall_rows_page_and_hit_in_model_rows_at_large_offsets() {
    use crate::{
        event::{Key, KeyEvent, Mods},
        geometry::Point,
        view::Ctx,
    };
    let m = FnTableModel::new(1_000_000, 1, |r, _| r.to_string());
    let mut t = Table::new(Rect::new(0, 0, 30, 11), Box::new(m), None, None).with_row_height(3);
    t.set_cursor(999_990, 0);
    assert_eq!(t.page_rows(), 3);
    let mut ctx = Ctx::new();
    assert!(t.on_key(KeyEvent::new(Key::PgDn, Mods::NONE), &mut ctx));
    assert_eq!(t.cursor(), (999_993, 0));
    assert_eq!(t.hit(Point::new(2, 10)), (Some(999_993), Some(0)));
    assert_eq!(t.cell_bounds(999_993, 0).unwrap().size().y, 1);
}

#[test]
fn tall_rows_read_only_visible_cells_once_per_frame() {
    use crate::{platform::HeadlessBackend, Program, View, Window};
    use std::{cell::Cell, rc::Rc};
    let calls = Rc::new(Cell::new(0));
    let counter = calls.clone();
    let model = FnTableModel::new(1_000_000, 1, move |r, _| {
        counter.set(counter.get() + 1);
        format!("row {r}\nsecond line\nthird line")
    });
    let mut app = Program::new(Box::new(HeadlessBackend::new(40, 16)), None, None);
    let mut window = Window::new(Rect::new(0, 0, 40, 14), "Tall rows", 1);
    let mut table = Table::new(window.interior(), Box::new(model), None, None).with_row_height(3);
    table.set_cursor(999_999, 0);
    let expected = ((table.vs().size.y - table.header_rows()) as usize).div_ceil(3);
    window.add(table);
    app.insert_window(window);
    calls.set(0);
    app.redraw();
    assert!(app.screen_text().contains("row 999999"));
    assert!(app.screen_text().contains("second line"));
    assert!(calls.get() > 0 && calls.get() <= expected, "{} calls, expected at most {expected}", calls.get());
}

#[test]
fn frozen_and_hidden_columns() {
    let m = FnTableModel::new(10, 50, |r, c| format!("{}{}", r, c));
    let mut cols: Vec<TableColumn> = (0..50).map(|_| TableColumn::new(8)).collect();
    cols[1] = TableColumn::new(8).visible(false);
    let mut t = Table::new(Rect::new(0, 0, 40, 10), Box::new(m), None, None).with_columns(cols).frozen(1);
    t.set_cursor(0, 30);
    let l = t.layout();
    // Первый слот — закреплённый столбец 0, скрытый столбец 1 не показан.
    assert_eq!(t.visible_cols()[l[0].vis], 0);
    assert!(!l.iter().any(|s| t.visible_cols()[s.vis] == 1));
    assert!(l.iter().any(|s| t.visible_cols()[s.vis] == 30));
}

#[test]
fn editing_does_not_write_to_a_remapped_proxy_row() {
    use super::{CellDisplay, CellEditor, SortFilterModel};
    use crate::view::Ctx;
    let proxy = SortFilterModel::new(people().editable(true));
    let mut table = Table::new(Rect::new(0, 0, 40, 10), Box::new(proxy.clone()), None, None)
        .editable(true)
        .with_columns(vec![TableColumn::new(12).with_cell_editor(CellEditor::InputLine { max_len: 20 }, CellDisplay::OnEdit)]);
    table.start_edit(Some('X'));
    proxy.set_filter(|_, row| row == 1);
    assert!(!table.finish_edit(true, &mut Ctx::new()));
    assert!(!table.is_editing());
    assert_eq!(proxy.cell(0, 0), "Анна");
    assert_eq!(proxy.with_source(|model| model.cell(0, 0)), "Иван");
}

#[test]
fn copy_selection() {
    let mut t = Table::new(Rect::new(0, 0, 40, 10), Box::new(people()), None, None).multi_select(true);
    t.select_rows(&[0, 2]);
    assert_eq!(t.copy_text(), "Иван\tТверь\t30\nПётр\tКазань\t100");
    t.clear_selection();
    t.set_cursor(1, 1);
    assert_eq!(t.copy_text(), "Москва");
}
