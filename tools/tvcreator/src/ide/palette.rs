//! Фильтрация палитры; индексы списка не являются индексами видов.
use super::*;

pub(super) const CATEGORIES: &[&str] = &["Все", "Раскладки", "Поля ввода", "Показ данных", "Основные"];

fn category(index: usize) -> usize {
    if index < 6 {
        return 1;
    }
    match WidgetKind::ALL[index - 6] {
        WidgetKind::InputLine
        | WidgetKind::InputLong
        | WidgetKind::Slider
        | WidgetKind::SpinBox
        | WidgetKind::DatePicker
        | WidgetKind::Calendar
        | WidgetKind::TimePicker
        | WidgetKind::DurationEdit
        | WidgetKind::Memo
        | WidgetKind::Combo
        | WidgetKind::History
        | WidgetKind::MultiCheckBoxes => 2,
        WidgetKind::TreeView
        | WidgetKind::Outline
        | WidgetKind::Markdown
        | WidgetKind::Sparkline
        | WidgetKind::BarChart
        | WidgetKind::Gauge
        | WidgetKind::Rating
        | WidgetKind::HexView
        | WidgetKind::DiffView
        | WidgetKind::PropertyGrid
        | WidgetKind::Spinner
        | WidgetKind::Breadcrumbs
        | WidgetKind::TreeTable
        | WidgetKind::LogView
        | WidgetKind::Table => 3,
        _ => 4,
    }
}

pub(super) fn palette_matches(query: &str, group: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let group = CATEGORIES.iter().position(|&s| s == group).unwrap_or(0);
    palette_items()
        .iter()
        .enumerate()
        .filter_map(|(i, label)| ((group == 0 || category(i) == group) && label.to_lowercase().contains(&query)).then_some(i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_supports_names_and_categories() {
        let matches = palette_matches("spinbox", "Поля ввода");
        assert_eq!(matches.len(), 1);
        assert_eq!(palette_node(&FormDoc::new("T"), matches[0]).unwrap().as_widget().unwrap().kind, WidgetKind::SpinBox);
        assert!(palette_matches("spinbox", "Раскладки").is_empty());
        assert_eq!(palette_matches("", "Раскладки"), (0..6).collect::<Vec<_>>());
        assert!(!palette_matches("ввод", "Все").is_empty());
    }
}
