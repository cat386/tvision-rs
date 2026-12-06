use tvision::*;

fn source() -> VecTableModel {
    VecTableModel::new(&["Name", "Count"], vec![vec!["Анна".into(), "10".into()], vec!["Борис".into(), "2".into()], vec!["Антон".into(), "2".into()]])
        .editable(true)
}

#[test]
fn filtering_sorting_and_mapping_do_not_reorder_source() {
    let proxy = SortFilterModel::new(source());
    proxy.set_filter(|model, row| model.cell(row, 0).starts_with('А'));
    assert!(proxy.set_sort(1, true));
    assert_eq!(proxy.row_count(), 2);
    assert_eq!(proxy.map_to_source(0), Some(2));
    assert_eq!(proxy.map_from_source(0), Some(1));
    assert_eq!(proxy.map_from_source(1), None);
    assert_eq!(proxy.map_to_source(2), None);
    assert_eq!(proxy.header(1), "Count");
    proxy.with_source(|model| assert_eq!(model.cell(0, 0), "Анна"));
    proxy.clear_filter();
    assert_eq!((0..3).map(|i| proxy.map_to_source(i).unwrap()).collect::<Vec<_>>(), vec![1, 2, 0]);
    proxy.clear_sort();
    assert_eq!(proxy.map_to_source(0), Some(0));
}

#[test]
fn clone_updates_and_edits_rebuild_filter_and_sort() {
    let proxy = SortFilterModel::new(source());
    let mut table_model = proxy.clone();
    let revision = proxy.revision();
    proxy.set_filter(|model, row| model.cell(row, 0).starts_with('А'));
    assert!(proxy.revision() != revision);
    assert!(table_model.editable(0, 0));
    assert!(table_model.set_cell(0, 0, "Вера"));
    assert_eq!(proxy.row_count(), 1);
    assert_eq!(proxy.cell(0, 0), "Антон");
    proxy.with_source(|model| assert_eq!(model.cell(0, 0), "Вера"));
    assert!(!table_model.set_cell(100, 0, "invalid"));
    assert!(!table_model.set_cell(0, 100, "invalid"));
    assert!(!table_model.editable(100, 0));
    assert_eq!(table_model.cell(100, 0), "");
    proxy.update_source(|model| model.rows.push(vec!["Ася".into(), "1".into()]));
    assert_eq!(table_model.row_count(), 2);
    assert!(!proxy.set_sort(100, true));
}

#[test]
fn sorting_mixed_values_is_total_and_stable() {
    let model = VecTableModel::new(&["Value"], ["2", "10", "1a", "2", "Я", "а"].iter().map(|value| vec![value.to_string()]).collect());
    let proxy = SortFilterModel::new(model);
    assert!(proxy.set_sort(0, true));
    assert_eq!((0..6).map(|i| proxy.map_to_source(i).unwrap()).collect::<Vec<_>>(), vec![0, 3, 1, 2, 5, 4]);
    assert!(proxy.set_sort(0, false));
    assert_eq!((0..6).map(|i| proxy.map_to_source(i).unwrap()).collect::<Vec<_>>(), vec![4, 5, 2, 1, 0, 3]);
}

#[test]
fn virtual_and_empty_models_are_supported() {
    let virtual_model = FnTableModel::new(1000, 1, |row, _| row.to_string());
    let mut proxy = SortFilterModel::new(virtual_model);
    proxy.set_filter(|_, row| row % 100 == 0);
    assert!(proxy.sort(0, false));
    assert_eq!(proxy.row_count(), 10);
    assert_eq!(proxy.cell(0, 0), "900");
    assert!(!proxy.editable(0, 0));
    assert!(!proxy.set_cell(0, 0, "1"));
    proxy.set_filter(|_, _| false);
    assert_eq!(proxy.row_count(), 0);
    assert_eq!(proxy.cell(0, 0), "");
}

#[test]
fn table_clamps_cursor_when_edit_filters_out_last_row() {
    let proxy = SortFilterModel::new(source());
    proxy.set_filter(|model, row| model.cell(row, 0).starts_with('А'));
    let mut table = Table::new(Rect::new(0, 0, 50, 10), Box::new(proxy.clone()), None, None).editable(true);
    table.set_state(sf::FOCUSED, true);
    table.set_cursor(1, 0);
    let mut ctx = Ctx::new();
    table.handle_event(&mut Event::Paste("Вера".into()), &mut ctx);
    table.handle_event(&mut Event::KeyDown(kb::ENTER), &mut ctx);
    assert_eq!(proxy.row_count(), 1);
    assert_eq!(table.cursor().0, 0);
}

#[test]
fn sort_reads_each_key_once_and_edit_uses_source_row() {
    use std::{cell::Cell, rc::Rc};
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let proxy = SortFilterModel::new(FnTableModel::new(200, 1, move |row, _| {
        count.set(count.get() + 1);
        row.to_string()
    }));
    proxy.set_sort(0, false);
    assert_eq!(calls.get(), 200);

    let mut proxy = SortFilterModel::new(source());
    proxy.set_sort(1, true);
    assert_eq!(proxy.map_to_source(0), Some(1));
    assert!(proxy.set_cell(0, 1, "20"));
    proxy.with_source(|model| {
        assert_eq!(model.cell(1, 1), "20");
        assert_eq!(model.cell(0, 1), "10");
    });
    assert_eq!(proxy.map_from_source(1), Some(2));
    proxy.update_source(|model| {
        model.headers.clear();
        model.rows.clear();
    });
    assert_eq!(proxy.row_count(), 0);
    assert_eq!(proxy.col_count(), 0);
    assert!(!proxy.set_sort(0, true));
}

#[test]
fn rejected_edit_and_invalid_sort_leave_state_unchanged() {
    let mut model = source();
    model.editable = false;
    let mut proxy = SortFilterModel::new(model);
    assert!(proxy.set_sort(1, false));
    let revision = proxy.revision();
    assert!(!proxy.set_cell(0, 0, "changed"));
    assert!(!proxy.set_sort(usize::MAX, true));
    assert_eq!(proxy.revision(), revision);
    assert_eq!(proxy.map_to_source(0), Some(0));
    assert_eq!(proxy.cell(0, 0), "Анна");
}
