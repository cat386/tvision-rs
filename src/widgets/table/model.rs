//! Модель данных таблицы: трейт `TableModel`, готовые модели
//! `VecTableModel` и `FnTableModel`, имена столбцов и «человеческое»
//! сравнение строк.

use std::cmp::Ordering;

/// Общий устойчивый порядок для прокси и дерева: числа перед текстом.
pub(super) fn sort_indices(rows: &mut [usize], key: impl Fn(usize) -> String, ascending: bool) {
    let mut keys: Vec<_> = rows
        .iter()
        .map(|&row| {
            let text = key(row);
            (row, text.trim().replace(',', ".").parse::<f64>().ok(), text.to_lowercase())
        })
        .collect();
    keys.sort_by(|a, b| {
        let order = match (a.1, b.1) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => a.2.cmp(&b.2),
        };
        if ascending {
            order
        } else {
            order.reverse()
        }
    });
    for (row, key) in rows.iter_mut().zip(keys) {
        *row = key.0;
    }
}

/// Источник данных таблицы.
///
/// Обязательны только `row_count`, `col_count` и `cell`; остальное —
/// по желанию (заголовки, правка, сортировка).
pub trait TableModel {
    /// Число строк.
    fn row_count(&self) -> usize;
    /// Число столбцов.
    fn col_count(&self) -> usize;
    /// Текст ячейки. Вызывается только для видимых ячеек.
    fn cell(&self, row: usize, col: usize) -> String;
    /// Версия отображения индексов строк. Меняется при перестроении
    /// порядка, чтобы редактор не записал данные в другую строку.
    fn revision(&self) -> u64 {
        0
    }
    /// Заголовок столбца (если у [`TableColumn`](super::TableColumn) не задан свой).
    /// По умолчанию — буквы, как в электронных таблицах: A, B, …, Z, AA…
    fn header(&self, col: usize) -> String {
        column_letters(col)
    }
    /// Можно ли править ячейку.
    fn editable(&self, _row: usize, _col: usize) -> bool {
        false
    }
    /// Записать новое значение. `false` — значение не принято.
    fn set_cell(&mut self, _row: usize, _col: usize, _value: &str) -> bool {
        false
    }
    /// Значение флажка, если ячейка поддерживает логическое значение.
    fn checked(&self, _row: usize, _col: usize) -> Option<bool> {
        None
    }
    /// Записать значение флажка.
    fn set_checked(&mut self, _row: usize, _col: usize, _checked: bool) -> bool {
        false
    }
    /// Отсортировать строки по столбцу. `false` — сортировка не поддерживается.
    fn sort(&mut self, _col: usize, _ascending: bool) -> bool {
        false
    }
}

/// Имя столбца в стиле электронных таблиц: 0 → «A», 25 → «Z», 26 → «AA».
pub fn column_letters(mut col: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push((b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    s.iter().rev().collect()
}

/// Сравнение строк «по-человечески»: если обе — числа, сравниваются как
/// числа, иначе — как текст без учёта регистра.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let na = a.trim().replace(',', ".").parse::<f64>();
    let nb = b.trim().replace(',', ".").parse::<f64>();
    match (na, nb) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Модель «данные в памяти»: строки — `Vec<String>`.
#[derive(Clone, Debug, Default)]
pub struct VecTableModel {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Разрешена ли правка ячеек.
    pub editable: bool,
}

impl VecTableModel {
    /// Модель с заголовками и строками.
    pub fn new(headers: &[&str], rows: Vec<Vec<String>>) -> Self {
        VecTableModel { headers: headers.iter().map(|s| s.to_string()).collect(), rows, editable: false }
    }

    /// Разрешить правку.
    pub fn editable(mut self, on: bool) -> Self {
        self.editable = on;
        self
    }
}

impl TableModel for VecTableModel {
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn col_count(&self) -> usize {
        self.headers.len().max(self.rows.iter().map(|r| r.len()).max().unwrap_or(0))
    }
    fn cell(&self, row: usize, col: usize) -> String {
        self.rows.get(row).and_then(|r| r.get(col)).cloned().unwrap_or_default()
    }
    fn header(&self, col: usize) -> String {
        self.headers.get(col).cloned().unwrap_or_else(|| column_letters(col))
    }
    fn editable(&self, _row: usize, _col: usize) -> bool {
        self.editable
    }
    fn set_cell(&mut self, row: usize, col: usize, value: &str) -> bool {
        match self.rows.get_mut(row) {
            Some(r) => {
                if r.len() <= col {
                    r.resize(col + 1, String::new());
                }
                r[col] = value.to_string();
                true
            }
            None => false,
        }
    }
    fn sort(&mut self, col: usize, ascending: bool) -> bool {
        // Устойчивая сортировка: равные строки сохраняют порядок.
        self.rows.sort_by(|a, b| {
            let o = natural_cmp(a.get(col).map(|s| s.as_str()).unwrap_or(""), b.get(col).map(|s| s.as_str()).unwrap_or(""));
            if ascending {
                o
            } else {
                o.reverse()
            }
        });
        true
    }
}

/// «Виртуальная» модель: ячейки вычисляются функцией по запросу.
/// Подходит для очень больших таблиц — данные не хранятся в памяти.
pub struct FnTableModel<F: Fn(usize, usize) -> String> {
    pub rows: usize,
    pub cols: usize,
    pub headers: Vec<String>,
    pub f: F,
}

impl<F: Fn(usize, usize) -> String> FnTableModel<F> {
    pub fn new(rows: usize, cols: usize, f: F) -> Self {
        FnTableModel { rows, cols, headers: Vec::new(), f }
    }
    /// Задать заголовки столбцов.
    pub fn headers(mut self, h: &[&str]) -> Self {
        self.headers = h.iter().map(|s| s.to_string()).collect();
        self
    }
}

impl<F: Fn(usize, usize) -> String> TableModel for FnTableModel<F> {
    fn row_count(&self) -> usize {
        self.rows
    }
    fn col_count(&self) -> usize {
        self.cols
    }
    fn cell(&self, row: usize, col: usize) -> String {
        (self.f)(row, col)
    }
    fn header(&self, col: usize) -> String {
        self.headers.get(col).cloned().unwrap_or_else(|| column_letters(col))
    }
}
