//! Виды форм, раскладок и виджетов: имена, подписи, значки, умолчания.

/// Что за окно описывает форма.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    /// Модальный диалог (`Dialog`), открывается по центру.
    Dialog,
    /// Обычное окно (`Window`): двигается, меняет размер.
    Window,
}

/// Вид раскладки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutKind {
    HBox,
    VBox,
    Grid,
    Form,
}

/// Вид виджета.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind {
    Label,
    StaticText,
    InputLine,
    Button,
    CheckBoxes,
    RadioButtons,
    ListBox,
    Table,
    ProgressBar,
    Line,
    // Поля ввода.
    Slider,
    InputLong,
    DatePicker,
    Calendar,
    Memo,
    Combo,
    History,
    MultiCheckBoxes,
    // Показ данных.
    TreeView,
    Outline,
    Markdown,
    Sparkline,
    BarChart,
    Spinner,
    Breadcrumbs,
    TreeTable,
    LogView,
    TimePicker,
    DurationEdit,
}

impl LayoutKind {
    pub const ALL: [LayoutKind; 4] = [LayoutKind::HBox, LayoutKind::VBox, LayoutKind::Grid, LayoutKind::Form];

    /// Имя в файле.
    pub fn key(self) -> &'static str {
        match self {
            LayoutKind::HBox => "hbox",
            LayoutKind::VBox => "vbox",
            LayoutKind::Grid => "grid",
            LayoutKind::Form => "form",
        }
    }
    /// Имя типа в коде (`HBox`…).
    pub fn rust(self) -> &'static str {
        match self {
            LayoutKind::HBox => "HBox",
            LayoutKind::VBox => "VBox",
            LayoutKind::Grid => "Grid",
            LayoutKind::Form => "Form",
        }
    }
    /// Значок в палитре и дереве объектов (см. [`WidgetKind::icon`]).
    pub fn icon(self) -> char {
        match self {
            LayoutKind::HBox => '═',
            LayoutKind::VBox => '║',
            LayoutKind::Grid => '╪',
            LayoutKind::Form => 'Ξ',
        }
    }
    pub fn from_key(s: &str) -> Option<LayoutKind> {
        LayoutKind::ALL.into_iter().find(|k| k.key() == s || k.rust().eq_ignore_ascii_case(s))
    }
}

impl WidgetKind {
    /// Все виды в порядке палитры.
    pub const ALL: [WidgetKind; 29] = [
        WidgetKind::Label,
        WidgetKind::StaticText,
        WidgetKind::InputLine,
        WidgetKind::Button,
        WidgetKind::CheckBoxes,
        WidgetKind::RadioButtons,
        WidgetKind::ListBox,
        WidgetKind::Table,
        WidgetKind::ProgressBar,
        WidgetKind::Line,
        WidgetKind::Slider,
        WidgetKind::InputLong,
        WidgetKind::DatePicker,
        WidgetKind::Calendar,
        WidgetKind::Memo,
        WidgetKind::Combo,
        WidgetKind::History,
        WidgetKind::MultiCheckBoxes,
        WidgetKind::TreeView,
        WidgetKind::Outline,
        WidgetKind::Markdown,
        WidgetKind::Sparkline,
        WidgetKind::BarChart,
        WidgetKind::Spinner,
        WidgetKind::Breadcrumbs,
        WidgetKind::TreeTable,
        WidgetKind::LogView,
        WidgetKind::TimePicker,
        WidgetKind::DurationEdit,
    ];

    /// Имя в файле.
    pub fn key(self) -> &'static str {
        match self {
            WidgetKind::Label => "label",
            WidgetKind::StaticText => "text",
            WidgetKind::InputLine => "input",
            WidgetKind::Button => "button",
            WidgetKind::CheckBoxes => "checkboxes",
            WidgetKind::RadioButtons => "radiobuttons",
            WidgetKind::ListBox => "listbox",
            WidgetKind::Table => "table",
            WidgetKind::ProgressBar => "progress",
            WidgetKind::Line => "line",
            WidgetKind::Slider => "slider",
            WidgetKind::InputLong => "inputlong",
            WidgetKind::DatePicker => "datepicker",
            WidgetKind::Calendar => "calendar",
            WidgetKind::Memo => "memo",
            WidgetKind::Combo => "combo",
            WidgetKind::History => "history",
            WidgetKind::MultiCheckBoxes => "multicheckboxes",
            WidgetKind::TreeView => "tree",
            WidgetKind::Outline => "outline",
            WidgetKind::Markdown => "markdown",
            WidgetKind::Sparkline => "sparkline",
            WidgetKind::BarChart => "barchart",
            WidgetKind::Spinner => "spinner",
            WidgetKind::Breadcrumbs => "breadcrumbs",
            WidgetKind::TreeTable => "treetable",
            WidgetKind::LogView => "log",
            WidgetKind::TimePicker => "time",
            WidgetKind::DurationEdit => "duration",
        }
    }
    /// Значок в палитре и дереве объектов: один символ шириной в клетку,
    /// который есть в Consolas, Cascadia Mono и Lucida Console (почти все —
    /// из набора CP437). Без emoji и символов двойной ширины.
    pub fn icon(self) -> char {
        match self {
            WidgetKind::Label => 'A',
            WidgetKind::StaticText => '…',
            WidgetKind::InputLine => '▬',
            WidgetKind::Button => '■',
            WidgetKind::CheckBoxes => '√',
            WidgetKind::RadioButtons => '○',
            WidgetKind::ListBox => '≡',
            WidgetKind::Table => '┼',
            WidgetKind::ProgressBar => '▓',
            WidgetKind::Line => '─',
            WidgetKind::Slider => '♦',
            WidgetKind::InputLong => '№',
            WidgetKind::DatePicker => '☼',
            WidgetKind::Calendar => '╬',
            WidgetKind::Memo => '¶',
            WidgetKind::Combo => '▼',
            WidgetKind::History => '↓',
            WidgetKind::MultiCheckBoxes => '±',
            WidgetKind::TreeView => '├',
            WidgetKind::Outline => '╞',
            WidgetKind::Markdown => '#',
            WidgetKind::Sparkline => '≈',
            WidgetKind::BarChart => '▄',
            WidgetKind::Spinner => '◙',
            WidgetKind::Breadcrumbs => '»',
            WidgetKind::TreeTable => '╟',
            WidgetKind::LogView => '‼',
            WidgetKind::TimePicker => 'Θ',
            WidgetKind::DurationEdit => 'Δ',
        }
    }
    /// Название для человека (палитра, дерево объектов).
    pub fn title(self) -> &'static str {
        match self {
            WidgetKind::Label => "Подпись (Label)",
            WidgetKind::StaticText => "Текст (StaticText)",
            WidgetKind::InputLine => "Строка ввода (InputLine)",
            WidgetKind::Button => "Кнопка (Button)",
            WidgetKind::CheckBoxes => "Флажки (CheckBoxes)",
            WidgetKind::RadioButtons => "Переключатели (RadioButtons)",
            WidgetKind::ListBox => "Список (ListBox)",
            WidgetKind::Table => "Таблица (Table)",
            WidgetKind::ProgressBar => "Полоса выполнения (ProgressBar)",
            WidgetKind::Line => "Линия (Line)",
            WidgetKind::Slider => "Ползунок (Slider)",
            WidgetKind::InputLong => "Поле числа (InputLong)",
            WidgetKind::DatePicker => "Поле даты (DatePicker)",
            WidgetKind::Calendar => "Календарь (Calendar)",
            WidgetKind::Memo => "Многострочное поле (Memo)",
            WidgetKind::Combo => "Выпадающий список (Combo)",
            WidgetKind::History => "История ввода (History)",
            WidgetKind::MultiCheckBoxes => "Флажки с состояниями (MultiCheckBoxes)",
            WidgetKind::TreeView => "Дерево (TreeView)",
            WidgetKind::Outline => "Структура (Outline)",
            WidgetKind::Markdown => "Markdown (MarkdownViewer)",
            WidgetKind::Sparkline => "Мини-график (Sparkline)",
            WidgetKind::BarChart => "Столбчатая диаграмма (BarChart)",
            WidgetKind::Spinner => "Индикатор занятости (Spinner)",
            WidgetKind::Breadcrumbs => "Путь (Breadcrumbs)",
            WidgetKind::TreeTable => "Дерево-таблица (TreeTable)",
            WidgetKind::LogView => "Журнал (LogView)",
            WidgetKind::TimePicker => "Время (TimePicker)",
            WidgetKind::DurationEdit => "Длительность (DurationEdit)",
        }
    }
    /// Приставка для имён новых виджетов: `button1`, `input2`…
    pub fn prefix(self) -> &'static str {
        match self {
            WidgetKind::Label => "label",
            WidgetKind::StaticText => "text",
            WidgetKind::InputLine => "input",
            WidgetKind::Button => "button",
            WidgetKind::CheckBoxes => "checks",
            WidgetKind::RadioButtons => "radios",
            WidgetKind::ListBox => "list",
            WidgetKind::Table => "table",
            WidgetKind::ProgressBar => "progress",
            WidgetKind::Line => "line",
            WidgetKind::Slider => "slider",
            WidgetKind::InputLong => "number",
            WidgetKind::DatePicker => "date",
            WidgetKind::Calendar => "calendar",
            WidgetKind::Memo => "memo",
            WidgetKind::Combo => "combo",
            WidgetKind::History => "history",
            WidgetKind::MultiCheckBoxes => "states",
            WidgetKind::TreeView => "tree",
            WidgetKind::Outline => "outline",
            WidgetKind::Markdown => "markdown",
            WidgetKind::Sparkline => "spark",
            WidgetKind::BarChart => "chart",
            WidgetKind::Spinner => "spinner",
            WidgetKind::Breadcrumbs => "path",
            WidgetKind::TreeTable => "treetable",
            WidgetKind::LogView => "log",
            WidgetKind::TimePicker => "time",
            WidgetKind::DurationEdit => "duration",
        }
    }
    pub fn from_key(s: &str) -> Option<WidgetKind> {
        WidgetKind::ALL.into_iter().find(|k| k.key() == s)
    }
    /// Можно ли сделать текущим (получает фокус по Tab). Совпадает с
    /// `of::SELECTABLE` настоящего виджета (проверяет тест).
    pub fn selectable(self) -> bool {
        !matches!(
            self,
            WidgetKind::Label
                | WidgetKind::StaticText
                | WidgetKind::ProgressBar
                | WidgetKind::Line
                | WidgetKind::Combo
                | WidgetKind::History
                | WidgetKind::Sparkline
                | WidgetKind::BarChart
                | WidgetKind::Spinner
        )
    }
    /// Есть ли у виджета данные (`get_data`/`set_data`). Совпадает с
    /// `has_data()` настоящего виджета (проверяет тест).
    pub fn has_data(self) -> bool {
        matches!(
            self,
            WidgetKind::InputLine
                | WidgetKind::CheckBoxes
                | WidgetKind::RadioButtons
                | WidgetKind::ListBox
                | WidgetKind::Table
                | WidgetKind::ProgressBar
                | WidgetKind::Slider
                | WidgetKind::InputLong
                | WidgetKind::DatePicker
                | WidgetKind::Calendar
                | WidgetKind::Memo
                | WidgetKind::Combo
                | WidgetKind::MultiCheckBoxes
                | WidgetKind::TreeTable
                | WidgetKind::LogView
                | WidgetKind::TimePicker
                | WidgetKind::DurationEdit
        )
    }
    /// Связывается с другим виджетом по имени (свойство «link»): подпись —
    /// с тем, что подписывает, выпадающий список и история — со строкой
    /// ввода. Такие виджеты создаются после остальных: им нужен id.
    pub fn links(self) -> bool {
        matches!(self, WidgetKind::Label | WidgetKind::Combo | WidgetKind::History)
    }
    /// Может ли `target` быть целью связи этого виджета.
    pub fn can_link_to(self, target: WidgetKind) -> bool {
        match self {
            WidgetKind::Label => !target.links(),
            WidgetKind::Combo | WidgetKind::History => matches!(target, WidgetKind::InputLine | WidgetKind::InputLong),
            _ => false,
        }
    }
    /// Многострочный текст: в свойствах `\n` — новая строка.
    pub fn multiline_text(self) -> bool {
        matches!(self, WidgetKind::StaticText | WidgetKind::Markdown)
    }
}
