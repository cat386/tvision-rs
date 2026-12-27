//! Узлы дерева формы: виджет, свойства элемента раскладки, узел, документ.

use super::*;

/// Свойства виджета. Используются не все: у каждого вида — свои (см.
/// [`crate::props`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub kind: WidgetKind,
    /// Имя переменной и поля в сгенерированной структуре.
    pub name: String,
    /// Надпись (подпись, текст, кнопка).
    pub text: String,
    /// Команда кнопки: `OK`, `CANCEL`… или своя `CM_ИМЯ`.
    pub command: String,
    /// Кнопка по умолчанию (Enter).
    pub default: bool,
    /// Длина строки ввода.
    pub max_len: usize,
    /// Пункты флажков, переключателей, списка; заголовки столбцов таблицы.
    pub items: Vec<String>,
    /// Подпись: имя виджета, который она подписывает.
    pub link: String,
    /// Полоса выполнения: максимум.
    pub max: i64,
    /// Линия: вертикальная (иначе горизонтальная), двойная, до рамки окна.
    pub vertical: bool,
    pub double: bool,
    pub to_frame: bool,
    /// Ползунок, поле числа: минимум (максимум — `max`).
    pub min: i64,
    /// История ввода: номер списка истории.
    pub history_id: u16,
    /// Флажки с состояниями: значок для каждого состояния.
    pub states: String,
    /// Журнал: предел суммарного размера сообщений в байтах (записей —
    /// не больше `max`).
    pub max_bytes: i64,
    /// Оттенок статуса Badge: 0–4.
    pub tone: u8,
}

impl Widget {
    /// Новый виджет со значениями по умолчанию.
    pub fn new(kind: WidgetKind, name: &str) -> Widget {
        let (text, items): (&str, Vec<&str>) = match kind {
            WidgetKind::Label => ("~П~одпись:", vec![]),
            WidgetKind::StaticText => ("Текст", vec![]),
            WidgetKind::Badge => ("Готово", vec![]),
            WidgetKind::SearchField => ("Поиск…", vec![]),
            WidgetKind::FilePickerField => ("*.txt", vec![]),
            WidgetKind::ValidationSummary => ("", vec!["Исправьте имя", "Исправьте адрес"]),
            WidgetKind::Hyperlink => ("~С~айт", vec!["https://example.com"]),
            WidgetKind::Timeline => ("", vec!["Запуск", "Событие"]),
            WidgetKind::Accordion => ("", vec!["Основное|Начальный текст", "Дополнительно|Дополнительный текст"]),
            WidgetKind::Button => ("~К~нопка", vec![]),
            WidgetKind::CheckBoxes => ("", vec!["~П~ервый", "~В~торой"]),
            WidgetKind::RadioButtons => ("", vec!["~О~дин", "~Д~ва"]),
            WidgetKind::ListBox => ("", vec!["Строка 1", "Строка 2"]),
            WidgetKind::Table => ("", vec!["Столбец 1", "Столбец 2"]),
            WidgetKind::InputLong => ("Число", vec![]),
            WidgetKind::Combo => ("", vec!["Первый", "Второй"]),
            WidgetKind::MultiCheckBoxes => ("", vec!["~П~ервый", "~В~торой"]),
            WidgetKind::Markdown => ("# Заголовок\n\nТекст с **выделением**.", vec![]),
            WidgetKind::BarChart => ("", vec!["Пн", "Вт", "Ср"]),
            WidgetKind::Spinner => ("Загрузка…", vec![]),
            WidgetKind::Breadcrumbs => ("дом/документы", vec![]),
            WidgetKind::TreeTable => ("", vec!["Имя", "Размер"]),
            WidgetKind::TimePicker => ("12:00:00", vec![]),
            WidgetKind::DurationEdit => ("00:05:00", vec![]),
            WidgetKind::Switch => ("Включено", vec![]),
            WidgetKind::SegmentedControl => ("", vec!["День", "Неделя", "Месяц"]),
            WidgetKind::PropertyGrid => ("", vec!["title", "visible"]),
            WidgetKind::HexView => ("Hello", vec![]),
            WidgetKind::DiffView => ("строка 1", vec!["строка 2"]),
            _ => ("", vec![]),
        };
        Widget {
            kind,
            name: name.to_string(),
            text: text.to_string(),
            command: if kind == WidgetKind::Button { "OK".into() } else { String::new() },
            default: false,
            max_len: if kind == WidgetKind::InputLong { 11 } else { 30 },
            items: items.into_iter().map(String::from).collect(),
            link: String::new(),
            max: match kind {
                WidgetKind::InputLong => 1000,
                WidgetKind::LogView => 1000,
                WidgetKind::DurationEdit => 86400,
                WidgetKind::Rating => 10,
                WidgetKind::Timeline => 1000,
                _ => 100,
            },
            vertical: false,
            double: false,
            to_frame: false,
            min: 0,
            history_id: 1,
            states: " +-".into(),
            max_bytes: 1_000_000,
            tone: 0,
        }
    }
}

/// Уточнения размера и места элемента (то, что в коде пишется через
/// `item(…)`) и его клетка в сетке.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemProps {
    pub stretch: u16,
    pub expand: bool,
    pub align_h: Alignment,
    pub align_v: Alignment,
    pub min_w: Option<i32>,
    pub min_h: Option<i32>,
    pub fixed_w: Option<i32>,
    pub fixed_h: Option<i32>,
    /// Сетка: явная клетка (строка, столбец); `None` — по порядку.
    pub cell: Option<(usize, usize)>,
    /// Сетка: сколько строк и столбцов занимает.
    pub span: (usize, usize),
    /// Форма: на всю ширину (обе колонки).
    pub wide: bool,
}

impl Default for ItemProps {
    fn default() -> Self {
        ItemProps {
            stretch: 0,
            expand: false,
            align_h: Alignment::Fill,
            align_v: Alignment::Fill,
            min_w: None,
            min_h: None,
            fixed_w: None,
            fixed_h: None,
            cell: None,
            span: (1, 1),
            wide: false,
        }
    }
}

impl ItemProps {
    /// Нет ли уточнений (тогда в коде — просто `id`).
    pub fn is_plain(&self) -> bool {
        self.stretch == 0
            && !self.expand
            && self.align_h == Alignment::Fill
            && self.align_v == Alignment::Fill
            && self.min_w.is_none()
            && self.min_h.is_none()
            && self.fixed_w.is_none()
            && self.fixed_h.is_none()
    }
}

/// Узел дерева формы.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeKind {
    Layout {
        kind: LayoutKind,
        /// Промежуток; `None` — по умолчанию для вида раскладки.
        spacing: Option<i32>,
        /// Поля: слева, сверху, справа, снизу.
        margins: [i32; 4],
        /// Сетка: столбцов при расстановке по порядку.
        columns: usize,
    },
    Widget(Widget),
    /// Пружина с коэффициентом.
    Stretch(u16),
    /// Пустое место в клетках.
    Space(i32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub kind: NodeKind,
    pub item: ItemProps,
    /// Дети (только у раскладок).
    pub children: Vec<Node>,
}

impl Node {
    pub fn layout(kind: LayoutKind) -> Node {
        Node { kind: NodeKind::Layout { kind, spacing: None, margins: [0; 4], columns: 2 }, item: ItemProps::default(), children: Vec::new() }
    }
    pub fn widget(w: Widget) -> Node {
        let mut item = ItemProps::default();
        if matches!(
            w.kind,
            WidgetKind::ListBox
                | WidgetKind::Table
                | WidgetKind::Memo
                | WidgetKind::TreeView
                | WidgetKind::Outline
                | WidgetKind::Markdown
                | WidgetKind::TreeTable
                | WidgetKind::LogView
                | WidgetKind::PropertyGrid
                | WidgetKind::HexView
                | WidgetKind::DiffView
        ) {
            item.min_w = Some(20);
            item.min_h = Some(5);
        }
        // Календарь не растягивается: сетка месяца — ровно 21 × 8.
        if w.kind == WidgetKind::Calendar {
            item.align_h = Alignment::Start;
        }
        Node { kind: NodeKind::Widget(w), item, children: Vec::new() }
    }
    pub fn stretch(f: u16) -> Node {
        Node { kind: NodeKind::Stretch(f), item: ItemProps::default(), children: Vec::new() }
    }
    pub fn space(n: i32) -> Node {
        Node { kind: NodeKind::Space(n), item: ItemProps::default(), children: Vec::new() }
    }
    pub fn is_layout(&self) -> bool {
        matches!(self.kind, NodeKind::Layout { .. })
    }
    pub fn as_widget(&self) -> Option<&Widget> {
        match &self.kind {
            NodeKind::Widget(w) => Some(w),
            _ => None,
        }
    }
    pub fn as_widget_mut(&mut self) -> Option<&mut Widget> {
        match &mut self.kind {
            NodeKind::Widget(w) => Some(w),
            _ => None,
        }
    }
    pub fn layout_kind(&self) -> Option<LayoutKind> {
        match self.kind {
            NodeKind::Layout { kind, .. } => Some(kind),
            _ => None,
        }
    }

    /// Значок узла в дереве объектов.
    pub fn icon(&self) -> char {
        match &self.kind {
            NodeKind::Layout { kind, .. } => kind.icon(),
            NodeKind::Widget(w) => w.kind.icon(),
            NodeKind::Stretch(_) => STRETCH_ICON,
            NodeKind::Space(_) => SPACE_ICON,
        }
    }

    /// Строка для дерева объектов.
    pub fn caption(&self) -> String {
        match &self.kind {
            NodeKind::Layout { kind, .. } => kind.rust().to_string(),
            NodeKind::Widget(w) => {
                let t = w.text.replace('~', "");
                let what = w.kind.title().split(" (").next().unwrap_or("");
                if t.is_empty() {
                    format!("{} — {}", w.name, what)
                } else {
                    format!("{} — {} «{}»", w.name, what, t)
                }
            }
            NodeKind::Stretch(f) => format!("пружина ×{}", f),
            NodeKind::Space(n) => format!("промежуток {}", n),
        }
    }
}

/// Документ формы.
#[derive(Clone, Debug, PartialEq)]
pub struct FormDoc {
    /// Имя структуры в коде (`LoginDialog`).
    pub name: String,
    /// Заголовок окна.
    pub title: String,
    pub kind: FormKind,
    /// Размер окна (если `auto_size` выключен — точный, иначе начальный).
    pub size: (i32, i32),
    /// Размер окна по содержимому (`adjust_size`).
    pub auto_size: bool,
    /// С какого номера нумеровать свои команды кнопок.
    pub command_base: u16,
    /// Корневая раскладка.
    pub root: Node,
}

impl Default for FormDoc {
    fn default() -> Self {
        FormDoc::new("Form1")
    }
}
