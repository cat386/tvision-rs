//! Общие правила значений; политика отказа или исправления остаётся у вызывающего кода.

pub(crate) fn valid_time(text: &str) -> bool {
    text.parse::<tvision::TimeOfDay>().is_ok()
}

pub(crate) fn valid_duration(text: &str, min: u64, max: u64) -> bool {
    tvision::parse_duration(text).is_some_and(|d| (min..=max).contains(&d.as_secs()))
}

/// Импорт и построитель одинаково исправляют отрицательный/обратный диапазон.
pub(crate) fn duration_bounds(min: i64, max: i64) -> (i64, i64) {
    let min = min.max(0);
    (min, max.max(min))
}
