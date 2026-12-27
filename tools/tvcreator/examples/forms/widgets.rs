//! Форма «Все виджеты» — сгенерировано TVCreator из «widgets.tvui».
//!
//! Не правьте этот файл вручную: изменения пропадут при следующей
//! генерации. Меняйте форму в TVCreator и генерируйте код заново.
//!
//! ```text
//! let (view, ui) = WidgetsWindow::create();
//! app.insert_window(view);
//! ```

#![allow(dead_code)]

use tvision::layout::*;
use tvision::*;

/// Элементы формы «Все виджеты»: id для `find` / `find_mut`.
pub struct WidgetsWindow {
    /// Подпись «Город:».
    pub label_city: ViewId,
    /// Строка ввода.
    pub city: ViewId,
    /// Выпадающий список.
    pub cities: ViewId,
    /// История ввода.
    pub city_history: ViewId,
    /// Подпись «Количество:».
    pub label_count: ViewId,
    /// Поле числа.
    pub count: ViewId,
    /// Подпись «Громкость:».
    pub label_volume: ViewId,
    /// Ползунок.
    pub volume: ViewId,
    /// Подпись «Копий:».
    pub label_copies: ViewId,
    /// Счётчик.
    pub copies: ViewId,
    /// Подпись «Дата:».
    pub label_date: ViewId,
    /// Поле даты.
    pub date: ViewId,
    /// Время.
    pub time: ViewId,
    /// Длительность.
    pub duration: ViewId,
    /// Флажки с состояниями.
    pub rights: ViewId,
    /// Многострочное поле.
    pub notes: ViewId,
    /// Календарь.
    pub calendar: ViewId,
    /// Путь «дом/документы/отчёты».
    pub path: ViewId,
    /// Индикатор занятости «Загрузка…».
    pub busy: ViewId,
    /// Мини-график.
    pub load: ViewId,
    /// Столбчатая диаграмма.
    pub sales: ViewId,
    /// Индикатор.
    pub cpu: ViewId,
    /// Оценка.
    pub score: ViewId,
    /// Статус.
    pub status: ViewId,
    /// Поиск.
    pub query: ViewId,
    /// Выбор файла.
    pub output_file: ViewId,
    /// Ошибки валидации.
    pub validation_errors: ViewId,
    /// Ссылка.
    pub website: ViewId,
    /// Лента времени.
    pub history: ViewId,
    /// Аккордеон.
    pub details: ViewId,
    /// Переключатель.
    pub enabled: ViewId,
    /// Сегменты.
    pub period: ViewId,
    /// Дерево.
    pub folders: ViewId,
    /// Структура.
    pub outline: ViewId,
    /// Markdown.
    pub help: ViewId,
    /// Дерево-таблица.
    pub files: ViewId,
    /// Журнал.
    pub events: ViewId,
    /// Сетка свойств.
    pub props: ViewId,
    /// HexView.
    pub dump: ViewId,
    /// Сравнение.
    pub patch: ViewId,
    /// Кнопка «OK».
    pub ok: ViewId,
    /// Кнопка «Отмена».
    pub cancel: ViewId,
}

impl WidgetsWindow {
    /// Создать окно «Все виджеты».
    pub fn create() -> (Window, WidgetsWindow) {
        let mut w = Window::new(Rect::new(0, 0, 90, 30), "Все виджеты", 0);
        let city = w.add(InputLine::new(Rect::default(), 30));
        let count = w.add(InputLong::new(Rect::default(), 6, 1, 999, 0, "Количество"));
        let volume = w.add(Slider::new(Rect::default(), 0, 10));
        let copies = w.add(SpinBox::new(Rect::default(), 1, 99));
        let date = w.add(DatePicker::new(Rect::default(), Date::today()));
        let time = w.add(TimePicker::new(Rect::default(), "12:34:56".parse().unwrap_or_default()));
        let duration = w.add(DurationEdit::new(Rect::default(), parse_duration("00:05:00").unwrap_or_default()).with_range(std::time::Duration::from_secs(0), std::time::Duration::from_secs(86400)));
        let rights = w.add(Cluster::multi_check_boxes(Rect::default(), &["~Ч~тение", "~З~апись", "~У~даление"], 3, cf::TWO_BITS, " +-"));
        let notes = w.add(Memo::new(Rect::default(), None, None));
        let calendar = w.add(Calendar::new(Point::new(0, 0), Date::today()));
        let path = w.add(Breadcrumbs::from_path(Rect::default(), "дом/документы/отчёты"));
        let busy = w.add(Spinner::new(Rect::default(), "Загрузка…"));
        let load = w.add(Sparkline::new(Rect::default()));
        let sales = w.add(BarChart::new(Rect::default()).with_bars(&[("Пн", 0.0), ("Вт", 0.0), ("Ср", 0.0)]));
        let cpu = w.add(Gauge::new(Rect::default(), 0, 100));
        let score = w.add(Rating::new(Rect::default(), 5));
        let status = w.add(Badge::new(Rect::default(), "Готово").with_tone(BadgeTone::Success));
        let query = w.add(SearchField::new(Rect::default(), 100).with_placeholder("Поиск…"));
        let output_file = w.add(FilePickerField::new(Rect::default(), "*.txt", 260));
        let validation_errors = w.add({
            let mut s = ValidationSummary::new(Rect::default());
            s.set_errors(vec!["Исправьте имя".to_string(), "Исправьте адрес".to_string()]);
            s
        });
        let website = w.add(Hyperlink::new(Rect::default(), "~С~айт", "https://example.com"));
        let history = w.add({
            let mut t = Timeline::new(Rect::default(), 100);
            for text in ["Запуск".to_string(), "Событие".to_string()] { t.push_text(&text); }
            t
        });
        let details = w.add(Accordion::new(Rect::default(), &[AccordionSection::new("Основное", "Начальный текст"), AccordionSection::new("Дополнительно", "Дополнительный текст")]));
        let enabled = w.add(Switch::new(Rect::default()).with_label("Включено").with_value(true));
        let period = w.add(SegmentedControl::new(Rect::default(), &[Segment::new("День"), Segment::new("Неделя"), Segment::new("Месяц")]));
        let folders = w.add(TreeView::new(Rect::default(), Vec::new(), None, None));
        let outline = w.add(Outline::new(Rect::default(), None, None, Vec::new()));
        let help = w.add(MarkdownViewer::new(Rect::default(), "# Справка\n\nТекст с **выделением**.", None));
        let files = w.add(TreeTable::new(Rect::default(), &["Имя", "Размер"], Vec::new(), None, None));
        let events = w.add(LogView::new(Rect::default(), None, None, 500, 65536));
        let props = w.add({
            let mut g = PropertyGrid::new(Rect::default());
            g.set_properties(vec![Property::text("title", ""), Property::text("visible", "")]);
            g
        });
        let dump = w.add(HexView::new(Rect::default(), "Hello".as_bytes().to_vec(), None));
        let patch = w.add(DiffView::new(Rect::default(), "строка 1", "строка 2", None, None));
        let ok = w.add(Button::new(Rect::default(), "O~K~", cm::OK, bf::DEFAULT));
        let cancel = w.add(Button::new(Rect::default(), "Отмена", cm::CANCEL, bf::NORMAL));
        let label_city = w.add(Label::new(Rect::default(), "~Г~ород:", Some(city)));
        let cities = w.add(Combo::new(Rect::new(0, 0, 3, 1), city, 0, &["Москва", "Казань", "Самара"]));
        let city_history = w.add(History::new(Rect::default(), city, 3));
        let label_count = w.add(Label::new(Rect::default(), "~К~оличество:", Some(count)));
        let label_volume = w.add(Label::new(Rect::default(), "Гр~о~мкость:", Some(volume)));
        let label_copies = w.add(Label::new(Rect::default(), "~К~опий:", Some(copies)));
        let label_date = w.add(Label::new(Rect::default(), "~Д~ата:", Some(date)));
        let hbox1 = HBox::new()
            .spacing(0)
            .add(city)
            .add(cities)
            .add(city_history);
        let form1 = Form::new()
            .row(label_city, hbox1)
            .row(label_count, count)
            .row(label_volume, volume)
            .row(label_copies, copies)
            .row(label_date, date)
            .row(time, duration);
        let vbox1 = VBox::new()
            .add(form1)
            .add(rights)
            .add(item(notes).stretch(1).min_width(30).min_height(4))
            .add(item(calendar).align_h(Alignment::Start));
        let hbox2 = HBox::new()
            .add(item(folders).stretch(1).min_width(16).min_height(5))
            .add(item(outline).stretch(1).min_width(16).min_height(5));
        let hbox3 = HBox::new()
            .add(item(files).stretch(1).min_width(16).min_height(5))
            .add(item(events).stretch(1).min_width(16).min_height(5));
        let hbox4 = HBox::new()
            .add(item(props).stretch(1).min_width(16).min_height(5))
            .add(item(dump).stretch(1).min_width(16).min_height(5))
            .add(item(patch).stretch(1).min_width(16).min_height(5));
        let hbox5 = HBox::new()
            .stretch(1)
            .add(ok)
            .add(cancel);
        let vbox2 = VBox::new()
            .add(path)
            .add(busy)
            .add(load)
            .add(sales)
            .add(cpu)
            .add(score)
            .add(status)
            .add(query)
            .add(output_file)
            .add(validation_errors)
            .add(website)
            .add(history)
            .add(details)
            .add(enabled)
            .add(period)
            .add(item(hbox2).stretch(1))
            .add(item(help).stretch(1).min_width(20).min_height(5))
            .add(item(hbox3).stretch(1))
            .add(item(hbox4).stretch(1))
            .add(hbox5);
        let hbox6 = HBox::new()
            .spacing(2)
            .margins(1, 1, 1, 1)
            .add(item(vbox1).stretch(1))
            .add(item(vbox2).stretch(1));
        w.set_layout(hbox6);
        w.adjust_size();
        w.select(city);
        (w, WidgetsWindow { label_city, city, cities, city_history, label_count, count, label_volume, volume, label_copies, copies, label_date, date, time, duration, rights, notes, calendar, path, busy, load, sales, cpu, score, status, query, output_file, validation_errors, website, history, details, enabled, period, folders, outline, help, files, events, props, dump, patch, ok, cancel })
    }
}
