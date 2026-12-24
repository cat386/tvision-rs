//! Настройки таблицы: выравнивание, описание столбца, режим выбора, цвета.

use crate::color::Attr;

/// Выравнивание текста в столбце.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Вид редактора ячейки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellEditor {
    InputLine { max_len: usize },
    CheckBox,
}

/// Когда показывать элемент в ячейке.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellDisplay {
    OnEdit,
    Always,
}

/// Описание столбца.
#[derive(Clone, Debug, PartialEq)]
pub struct TableColumn {
    /// Свой заголовок (`None` — заголовок из модели).
    pub title: Option<String>,
    /// Ширина в ячейках экрана.
    pub width: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub align: Align,
    /// Скрытый столбец не показывается и пропускается курсором.
    pub visible: bool,
    /// Можно менять ширину (мышью или Ctrl+←/→).
    pub resizable: bool,
    /// Можно сортировать щелчком по заголовку.
    pub sortable: bool,
    pub cell_editor: Option<(CellEditor, CellDisplay)>,
}

impl Default for TableColumn {
    fn default() -> Self {
        TableColumn {
            title: None,
            width: 12,
            min_width: 1,
            max_width: 200,
            align: Align::Left,
            visible: true,
            resizable: true,
            sortable: true,
            cell_editor: None,
        }
    }
}

impl TableColumn {
    /// Столбец заданной ширины.
    pub fn new(width: i32) -> Self {
        TableColumn { width: width.max(1), ..Default::default() }
    }
    /// Использовать виджет для правки. Правку также нужно разрешить в таблице
    /// и модели. У флажка модель должна поддерживать логическое значение.
    pub fn with_cell_editor(mut self, editor: CellEditor, display: CellDisplay) -> Self {
        self.cell_editor = Some((editor, display));
        self
    }

    pub fn title(mut self, t: &str) -> Self {
        self.title = Some(t.to_string());
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn limits(mut self, min: i32, max: i32) -> Self {
        self.min_width = min.max(1);
        self.max_width = max.max(self.min_width);
        self.width = self.width.clamp(self.min_width, self.max_width);
        self
    }
    pub fn visible(mut self, v: bool) -> Self {
        self.visible = v;
        self
    }
    pub fn resizable(mut self, v: bool) -> Self {
        self.resizable = v;
        self
    }
    pub fn sortable(mut self, v: bool) -> Self {
        self.sortable = v;
        self
    }
}

/// Что выбирает курсор.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectionMode {
    /// Одна ячейка (←/→ двигают курсор по столбцам).
    #[default]
    Cell,
    /// Строка целиком (←/→ прокручивают столбцы).
    Row,
}

/// Свои цвета таблицы (готовые атрибуты, без палитры).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableColors {
    pub normal: Attr,
    /// Чётные строки при включённой «зебре».
    pub zebra: Attr,
    pub header: Attr,
    /// Заголовок столбца, по которому отсортировано.
    pub header_sorted: Attr,
    /// Курсор, когда таблица в фокусе.
    pub cursor: Attr,
    /// Курсор, когда таблица не в фокусе.
    pub cursor_inactive: Attr,
    /// Выделенные строки.
    pub selected: Attr,
    /// Линии сетки.
    pub grid: Attr,
    /// Номера строк.
    pub row_number: Attr,
}

/// Цвета на случай, если у владельца нет подходящей палитры.
pub const DEFAULT_TABLE_COLORS: TableColors = TableColors {
    normal: 0x1E,
    zebra: 0x1F,
    header: 0x70,
    header_sorted: 0x74,
    cursor: 0x2F,
    cursor_inactive: 0x30,
    selected: 0x3E,
    grid: 0x17,
    row_number: 0x13,
};

/// «Зебра» по умолчанию: тот же цвет с чуть другим фоном
/// (см. [`crate::color::shade_bg`]; работает и для 256-цветного фона).
pub(super) fn zebra_of(a: Attr) -> Attr {
    crate::color::shade_bg(a)
}
