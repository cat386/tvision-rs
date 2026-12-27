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

// Одна строка задаёт вид и его неизменяемые метаданные в порядке палитры.
macro_rules! widget_kinds {
    ($count:literal; $($kind:ident => ($key:literal, $icon:literal, $palette_icon:literal, $title:literal, $prefix:literal)),+ $(,)?) => {
        /// Вид виджета.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum WidgetKind { $($kind),+ }

        impl WidgetKind {
            /// Все виды в порядке палитры.
            pub const ALL: [WidgetKind; $count] = [$(WidgetKind::$kind),+];
            /// Имя в файле.
            pub fn key(self) -> &'static str { match self { $(Self::$kind => $key),+ } }
            /// Одноклеточный значок в дереве объектов.
            pub fn icon(self) -> char { match self { $(Self::$kind => $icon),+ } }
            /// Значок палитры шириной до двух экранных колонок.
            pub fn palette_icon(self) -> &'static str { match self { $(Self::$kind => $palette_icon),+ } }
            /// Название для человека.
            pub fn title(self) -> &'static str { match self { $(Self::$kind => $title),+ } }
            /// Приставка для имён новых виджетов.
            pub fn prefix(self) -> &'static str { match self { $(Self::$kind => $prefix),+ } }
        }
    };
}

widget_kinds! { 44;
    Label => ("label", 'A', "🏷️", "Подпись (Label)", "label"),
    StaticText => ("text", '…', "📄", "Текст (StaticText)", "text"),
    InputLine => ("input", '▬', "⌨️", "Строка ввода (InputLine)", "input"),
    Button => ("button", '■', "■", "Кнопка (Button)", "button"),
    CheckBoxes => ("checkboxes", '√', "☑️", "Флажки (CheckBoxes)", "checks"),
    RadioButtons => ("radiobuttons", '○', "◉", "Переключатели (RadioButtons)", "radios"),
    ListBox => ("listbox", '≡', "📋", "Список (ListBox)", "list"),
    Table => ("table", '┼', "┼", "Таблица (Table)", "table"),
    ProgressBar => ("progress", '▓', "▓", "Полоса выполнения (ProgressBar)", "progress"),
    Gauge => ("gauge", '⌁', "⌁", "Индикатор (Gauge)", "gauge"),
    Rating => ("rating", '★', "★", "Оценка (Rating)", "rating"),
    Switch => ("switch", '◈', "⇄", "Переключатель (Switch)", "switch"),
    SegmentedControl => ("segmented", '▣', "▤", "Сегменты (SegmentedControl)", "segments"),
    Line => ("line", '─', "─", "Линия (Line)", "line"),
    Slider => ("slider", '♦', "🎚️", "Ползунок (Slider)", "slider"),
    SpinBox => ("spinbox", '⇅', "⇅", "Счётчик (SpinBox)", "spin"),
    InputLong => ("inputlong", '№', "🔢", "Поле числа (InputLong)", "number"),
    DatePicker => ("datepicker", '☼', "📅", "Поле даты (DatePicker)", "date"),
    Calendar => ("calendar", '╬', "🗓️", "Календарь (Calendar)", "calendar"),
    Memo => ("memo", '¶', "📝", "Многострочное поле (Memo)", "memo"),
    Combo => ("combo", '▼', "▼", "Выпадающий список (Combo)", "combo"),
    History => ("history", '↓', "↶", "История ввода (History)", "history"),
    MultiCheckBoxes => ("multicheckboxes", '±', "±", "Флажки с состояниями (MultiCheckBoxes)", "states"),
    TreeView => ("tree", '├', "🌳", "Дерево (TreeView)", "tree"),
    Outline => ("outline", '╞', "☷", "Структура (Outline)", "outline"),
    Markdown => ("markdown", '#', "#", "Markdown (MarkdownViewer)", "markdown"),
    Sparkline => ("sparkline", '≈', "📈", "Мини-график (Sparkline)", "spark"),
    BarChart => ("barchart", '▄', "📊", "Столбчатая диаграмма (BarChart)", "chart"),
    Spinner => ("spinner", '◙', "🔄", "Индикатор занятости (Spinner)", "spinner"),
    Breadcrumbs => ("breadcrumbs", '»', "»", "Путь (Breadcrumbs)", "path"),
    TreeTable => ("treetable", '╟', "╟", "Дерево-таблица (TreeTable)", "treetable"),
    LogView => ("log", '‼', "📜", "Журнал (LogView)", "log"),
    TimePicker => ("time", 'Θ', "🕒", "Время (TimePicker)", "time"),
    DurationEdit => ("duration", 'Δ', "⏱️", "Длительность (DurationEdit)", "duration"),
    PropertyGrid => ("propgrid", '▤', "⚙️", "Сетка свойств (PropertyGrid)", "props"),
    HexView => ("hexview", '⌗', "⌗", "HexView", "hex"),
    DiffView => ("diffview", '⇋', "⇋", "Сравнение (DiffView)", "diff"),
    Badge => ("badge", '!', "!", "Статус (Badge)", "badge"),
    SearchField => ("search", '⌕', "⌕", "Поиск (SearchField)", "search"),
    FilePickerField => ("filepicker", 'F', "📁", "Выбор файла (FilePickerField)", "file"),
    ValidationSummary => ("validation", '×', "×", "Ошибки валидации (ValidationSummary)", "errors"),
    Hyperlink => ("hyperlink", '→', "→", "Ссылка (Hyperlink)", "link"),
    Timeline => ("timeline", '┋', "┋", "Лента времени (Timeline)", "timeline"),
    Accordion => ("accordion", '⌄', "⌄", "Аккордеон (Accordion)", "accordion"),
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
    /// Значок в дереве объектов (см. [`WidgetKind::icon`]).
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
                | WidgetKind::Badge
                | WidgetKind::ProgressBar
                | WidgetKind::Gauge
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
                | WidgetKind::SearchField
                | WidgetKind::FilePickerField
                | WidgetKind::CheckBoxes
                | WidgetKind::RadioButtons
                | WidgetKind::ListBox
                | WidgetKind::ValidationSummary
                | WidgetKind::Timeline
                | WidgetKind::Accordion
                | WidgetKind::Table
                | WidgetKind::ProgressBar
                | WidgetKind::Gauge
                | WidgetKind::Rating
                | WidgetKind::Switch
                | WidgetKind::SegmentedControl
                | WidgetKind::Slider
                | WidgetKind::SpinBox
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
