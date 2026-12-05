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
fn copy_selection() {
    let mut t = Table::new(Rect::new(0, 0, 40, 10), Box::new(people()), None, None).multi_select(true);
    t.select_rows(&[0, 2]);
    assert_eq!(t.copy_text(), "Иван\tТверь\t30\nПётр\tКазань\t100");
    t.clear_selection();
    t.set_cursor(1, 1);
    assert_eq!(t.copy_text(), "Москва");
}
