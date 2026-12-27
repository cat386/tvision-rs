//! Свойства узлов для редактора свойств: что показать и как поменять.

use tvision::layout::Alignment;
use tvision::Property;

use crate::model::*;

/// Что выбрано: сама форма или узел дерева.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sel {
    Form,
    Node(Vec<usize>),
}

/// Как редактируется свойство.
#[derive(Clone, Debug, PartialEq)]
pub enum PropKind {
    /// Строка.
    Text,
    /// Целое в пределах.
    Int(i64, i64),
    /// Целое или пусто (не задано).
    OptInt(i64, i64),
    /// Да/нет — Enter переключает.
    Bool,
    /// Один из вариантов — Enter выбирает следующий.
    Choice(Vec<&'static str>),
    /// Список через «;».
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub key: &'static str,
    pub label: &'static str,
    pub value: String,
    pub kind: PropKind,
}

fn p(key: &'static str, label: &'static str, value: impl Into<String>, kind: PropKind) -> Prop {
    Prop { key, label, value: value.into(), kind }
}

fn yes(b: bool) -> &'static str {
    if b {
        "да"
    } else {
        "нет"
    }
}

/// Пределы чисел ползунка.
const NUM: i64 = 1_000_000_000;

const ALIGN: [&str; 4] = ["заполнить", "в начало", "по центру", "в конец"];

fn align_name(a: Alignment) -> &'static str {
    match a {
        Alignment::Fill => ALIGN[0],
        Alignment::Start => ALIGN[1],
        Alignment::Center => ALIGN[2],
        Alignment::End => ALIGN[3],
    }
}

fn align_of(s: &str) -> Option<Alignment> {
    [Alignment::Fill, Alignment::Start, Alignment::Center, Alignment::End].into_iter().zip(ALIGN).find(|(_, n)| *n == s).map(|(a, _)| a)
}

fn opt(v: Option<i32>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// Строки для панели [`PropertyGrid`](tvision::PropertyGrid) в среде.
pub fn props_to_grid(list: &[Prop]) -> Vec<Property> {
    list.iter()
        .map(|p| match &p.kind {
            PropKind::Bool => Property::boolean(p.label, p.value == "да"),
            PropKind::Choice(opts) if opts.is_empty() => Property::read_only(p.label, &p.value),
            PropKind::Choice(opts) => {
                let n = opts.iter().position(|&s| s == p.value.as_str()).unwrap_or(0);
                Property::enum_choice(p.label, opts, n)
            }
            _ => Property::text(p.label, &p.value),
        })
        .collect()
}

/// Значение из сетки — в формат [`set_prop`].
pub fn grid_value_for_doc(kind: &PropKind, row: &Property) -> String {
    match kind {
        PropKind::Text if matches!(row.kind, tvision::PropKind::Enum(_)) => {
            let tvision::PropKind::Enum(options) = &row.kind else { unreachable!() };
            row.value.parse::<usize>().ok().and_then(|i| options.get(i)).cloned().unwrap_or_default()
        }
        PropKind::Bool => {
            if row.value == "1" || row.value.eq_ignore_ascii_case("true") {
                "да".into()
            } else {
                "нет".into()
            }
        }
        PropKind::Choice(opts) => {
            let i = row.value.parse::<usize>().unwrap_or(0);
            opts.get(i).unwrap_or(&"").to_string()
        }
        _ => row.value.clone(),
    }
}

/// Свойства выбранного.
pub fn props(doc: &FormDoc, sel: &Sel) -> Vec<Prop> {
    let path = match sel {
        Sel::Form => return form_props(doc),
        Sel::Node(p) => p,
    };
    let Some(n) = doc.node(path) else { return vec![] };
    let mut out = Vec::new();
    match &n.kind {
        NodeKind::Layout { kind, spacing, margins, columns } => {
            out.push(p("layout.kind", "Раскладка", kind.rust(), PropKind::Choice(vec!["HBox", "VBox", "Grid", "Form"])));
            out.push(p("layout.spacing", "Промежуток (пусто — обычный)", opt(*spacing), PropKind::OptInt(0, 20)));
            out.push(p(
                "layout.margins",
                "Поля: слева, сверху, справа, снизу",
                margins.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(", "),
                PropKind::Text,
            ));
            if *kind == LayoutKind::Grid {
                out.push(p("layout.columns", "Столбцов (по порядку)", columns.to_string(), PropKind::Int(1, 20)));
            }
        }
        NodeKind::Widget(w) => {
            out.push(p("w.name", "Имя", &w.name, PropKind::Text));
            out.push(p("w.class", "Класс", w.kind.title(), PropKind::Choice(vec![])));
            widget_props(&mut out, w);
        }
        NodeKind::Stretch(f) => out.push(p("stretch.factor", "Коэффициент", f.to_string(), PropKind::Int(1, 100))),
        NodeKind::Space(s) => out.push(p("space.size", "Клеток", s.to_string(), PropKind::Int(0, 100))),
    }
    item_props(&mut out, doc, path, n);
    out
}

/// Свойства самой формы.
fn form_props(doc: &FormDoc) -> Vec<Prop> {
    vec![
        p("form.name", "Имя типа", &doc.name, PropKind::Text),
        p("form.title", "Заголовок", &doc.title, PropKind::Text),
        p("form.kind", "Вид", if doc.kind == FormKind::Dialog { "Dialog" } else { "Window" }, PropKind::Choice(vec!["Dialog", "Window"])),
        p("form.width", "Ширина", doc.size.0.to_string(), PropKind::Int(16, 250)),
        p("form.height", "Высота", doc.size.1.to_string(), PropKind::Int(6, 100)),
        p("form.auto_size", "Размер по содержимому", yes(doc.auto_size), PropKind::Bool),
        p("form.command_base", "Свои команды с номера", doc.command_base.to_string(), PropKind::Int(100, 250)),
    ]
}

/// Свойства виджета своего вида.
fn widget_props(out: &mut Vec<Prop>, w: &Widget) {
    match w.kind {
        WidgetKind::Label => {
            out.push(p("w.text", "Текст (~буква~ — горячая)", &w.text, PropKind::Text));
            out.push(p("w.link", "Подписывает (имя виджета)", &w.link, PropKind::Text));
        }
        WidgetKind::StaticText => out.push(p("w.text", "Текст (\\n — новая строка)", w.text.replace('\n', "\\n"), PropKind::Text)),
        WidgetKind::Badge => {
            out.push(p("w.text", "Статус", &w.text, PropKind::Text));
            out.push(p(
                "w.tone",
                "Оттенок (0 нейтральный, 1 успех, 2 предупреждение, 3 ошибка, 4 информация)",
                w.tone.to_string(),
                PropKind::Int(0, 4),
            ));
        }
        WidgetKind::Button => {
            out.push(p("w.text", "Надпись", &w.text, PropKind::Text));
            out.push(p("w.command", "Команда (OK, CANCEL… или CM_ИМЯ)", &w.command, PropKind::Text));
            out.push(p("w.default", "По умолчанию (Enter)", yes(w.default), PropKind::Bool));
        }
        WidgetKind::InputLine => out.push(p("w.max_len", "Длина", w.max_len.to_string(), PropKind::Int(1, 255))),
        WidgetKind::SearchField => {
            out.push(p("w.text", "Подсказка", &w.text, PropKind::Text));
            out.push(p("w.max_len", "Длина", w.max_len.to_string(), PropKind::Int(1, 255)));
        }
        WidgetKind::FilePickerField => {
            out.push(p("w.text", "Шаблон файла", &w.text, PropKind::Text));
            out.push(p("w.max_len", "Длина", w.max_len.to_string(), PropKind::Int(1, 255)));
        }
        WidgetKind::ValidationSummary => out.push(p("w.items", "Ошибки (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::Hyperlink => {
            out.push(p("w.text", "Надпись (~буква~ — горячая)", &w.text, PropKind::Text));
            out.push(p("w.items", "URL (первый пункт)", w.items.first().cloned().unwrap_or_default(), PropKind::Text));
        }
        WidgetKind::Timeline => {
            out.push(p("w.max", "Записей не больше", w.max.to_string(), PropKind::Int(1, LOG_MAX)));
            out.push(p("w.items", "Записи (через ;)", w.items.join("; "), PropKind::List));
        }
        WidgetKind::Accordion => out.push(p("w.items", "Секции title|text (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::CheckBoxes | WidgetKind::RadioButtons | WidgetKind::ListBox => {
            out.push(p("w.items", "Пункты (через ;)", w.items.join("; "), PropKind::List))
        }
        WidgetKind::Table => out.push(p("w.items", "Столбцы (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::ProgressBar | WidgetKind::Gauge => out.push(p("w.max", "Максимум", w.max.to_string(), PropKind::Int(1, 1_000_000_000))),
        WidgetKind::Rating => out.push(p("w.max", "Звёзд (max)", w.max.to_string(), PropKind::Int(1, 10))),
        WidgetKind::Switch => {
            out.push(p("w.text", "Подпись", &w.text, PropKind::Text));
            out.push(p("w.default", "Включён по умолчанию", yes(w.default), PropKind::Bool));
        }
        WidgetKind::SegmentedControl => out.push(p("w.items", "Сегменты (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::Line => {
            out.push(p("w.vertical", "Вертикальная", yes(w.vertical), PropKind::Bool));
            out.push(p("w.double", "Двойная", yes(w.double), PropKind::Bool));
            out.push(p("w.to_frame", "До рамки окна", yes(w.to_frame), PropKind::Bool));
        }
        WidgetKind::Slider | WidgetKind::SpinBox => {
            out.push(p("w.min", "Минимум", w.min.to_string(), PropKind::Int(-NUM, NUM)));
            out.push(p("w.max", "Максимум", w.max.to_string(), PropKind::Int(-NUM, NUM)));
        }
        WidgetKind::InputLong => {
            out.push(p("w.text", "Название (в сообщениях об ошибке)", &w.text, PropKind::Text));
            out.push(p("w.max_len", "Длина", w.max_len.to_string(), PropKind::Int(1, 20)));
            out.push(p("w.min", "Минимум", w.min.to_string(), PropKind::Int(i32::MIN as i64, u32::MAX as i64)));
            out.push(p("w.max", "Максимум", w.max.to_string(), PropKind::Int(i32::MIN as i64, u32::MAX as i64)));
        }
        WidgetKind::Combo => {
            out.push(p("w.link", "Строка ввода (имя)", &w.link, PropKind::Text));
            out.push(p("w.items", "Пункты (через ;)", w.items.join("; "), PropKind::List));
        }
        WidgetKind::History => {
            out.push(p("w.link", "Строка ввода (имя)", &w.link, PropKind::Text));
            out.push(p("w.history_id", "Номер истории", w.history_id.to_string(), PropKind::Int(0, u16::MAX as i64)));
        }
        WidgetKind::MultiCheckBoxes => {
            out.push(p("w.items", "Пункты (через ;)", w.items.join("; "), PropKind::List));
            out.push(p("w.states", "Значки состояний (символ на состояние)", &w.states, PropKind::Text));
        }
        WidgetKind::Markdown => out.push(p("w.text", "Текст Markdown (\\n — новая строка)", w.text.replace('\n', "\\n"), PropKind::Text)),
        WidgetKind::BarChart => out.push(p("w.items", "Столбики (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::Spinner => out.push(p("w.text", "Надпись", &w.text, PropKind::Text)),
        WidgetKind::Breadcrumbs => out.push(p("w.text", "Путь (через /)", &w.text, PropKind::Text)),
        WidgetKind::TreeTable => out.push(p("w.items", "Столбцы (через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::LogView => {
            out.push(p("w.max", "Записей не больше", w.max.to_string(), PropKind::Int(1, LOG_MAX)));
            out.push(p("w.max_bytes", "Байт сообщений не больше", w.max_bytes.to_string(), PropKind::Int(1, LOG_MAX)));
        }
        WidgetKind::TimePicker => out.push(p("w.text", "Время (ЧЧ:ММ:СС)", &w.text, PropKind::Text)),
        WidgetKind::DurationEdit => {
            out.push(p("w.text", "Длительность (ЧЧ:ММ:СС)", &w.text, PropKind::Text));
            out.push(p("w.min", "Минимум (секунд)", w.min.to_string(), PropKind::Int(0, NUM)));
            out.push(p("w.max", "Максимум (секунд)", w.max.to_string(), PropKind::Int(0, NUM)));
        }
        WidgetKind::PropertyGrid => out.push(p("w.items", "Свойства (имена через ;)", w.items.join("; "), PropKind::List)),
        WidgetKind::HexView => out.push(p("w.text", "Данные (текст → байты UTF-8)", &w.text, PropKind::Text)),
        WidgetKind::DiffView => {
            out.push(p("w.text", "Старый текст", w.text.replace('\n', "\\n"), PropKind::Text));
            out.push(p("w.items", "Новый текст (первый пункт)", w.items.first().cloned().unwrap_or_default(), PropKind::Text));
        }
        WidgetKind::DatePicker | WidgetKind::Calendar | WidgetKind::Memo | WidgetKind::TreeView | WidgetKind::Outline | WidgetKind::Sparkline => {}
    }
}

/// Место узла в родительской раскладке.
fn item_props(out: &mut Vec<Prop>, doc: &FormDoc, path: &[usize], n: &Node) {
    // Место в родительской раскладке.
    if !path.is_empty() && !matches!(n.kind, NodeKind::Stretch(_) | NodeKind::Space(_)) {
        let it = &n.item;
        out.push(p("item.stretch", "Растяжение", it.stretch.to_string(), PropKind::Int(0, 100)));
        out.push(p("item.expand", "Тянуться во все стороны", yes(it.expand), PropKind::Bool));
        out.push(p("item.align_h", "По горизонтали", align_name(it.align_h), PropKind::Choice(ALIGN.to_vec())));
        out.push(p("item.align_v", "По вертикали", align_name(it.align_v), PropKind::Choice(ALIGN.to_vec())));
        out.push(p("item.min_w", "Мин. ширина", opt(it.min_w), PropKind::OptInt(0, 250)));
        out.push(p("item.min_h", "Мин. высота", opt(it.min_h), PropKind::OptInt(0, 100)));
        out.push(p("item.fixed_w", "Ширина ровно", opt(it.fixed_w), PropKind::OptInt(0, 250)));
        out.push(p("item.fixed_h", "Высота ровно", opt(it.fixed_h), PropKind::OptInt(0, 100)));
    }
    if !path.is_empty() {
        let parent = doc.node(&path[..path.len() - 1]).and_then(|n| n.layout_kind());
        let it = &n.item;
        if parent == Some(LayoutKind::Grid) {
            out.push(p(
                "item.cell",
                "Клетка: строка, столбец (пусто — по порядку)",
                it.cell.map(|(r, c)| format!("{}, {}", r, c)).unwrap_or_default(),
                PropKind::Text,
            ));
            out.push(p("item.span", "Занимает: строк, столбцов", format!("{}, {}", it.span.0, it.span.1), PropKind::Text));
        }
        if parent == Some(LayoutKind::Form) {
            out.push(p("item.wide", "На всю ширину формы", yes(it.wide), PropKind::Bool));
        }
    }
}

/// Следующее значение для Enter: «да» ↔ «нет», следующий вариант.
/// `None` — свойство правится вводом текста.
pub fn next_value(prop: &Prop) -> Option<String> {
    match &prop.kind {
        PropKind::Bool => Some(yes(prop.value != "да").to_string()),
        PropKind::Choice(v) if !v.is_empty() => {
            let i = v.iter().position(|x| *x == prop.value).map_or(0, |i| (i + 1) % v.len());
            Some(v[i].to_string())
        }
        _ => None,
    }
}

fn ints(s: &str, n: usize) -> Result<Vec<i64>, String> {
    let v: Result<Vec<i64>, _> = s.split(',').map(|x| x.trim().parse::<i64>()).collect();
    match v {
        Ok(v) if v.len() == n => Ok(v),
        _ => Err(format!("Нужно {} целых числа через запятую.", n)),
    }
}

fn int_in(s: &str, lo: i64, hi: i64) -> Result<i64, String> {
    match s.trim().parse::<i64>() {
        Ok(v) if (lo..=hi).contains(&v) => Ok(v),
        _ => Err(format!("Нужно целое число от {} до {}.", lo, hi)),
    }
}

fn opt_in(s: &str, lo: i64, hi: i64) -> Result<Option<i32>, String> {
    if s.trim().is_empty() {
        Ok(None)
    } else {
        int_in(s, lo, hi).map(|v| Some(v as i32))
    }
}

fn list(s: &str) -> Vec<String> {
    s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Поменять свойство. Ошибка — сообщение для человека; документ при
/// ошибке не меняется.
pub fn set_prop(doc: &mut FormDoc, sel: &Sel, key: &str, value: &str) -> Result<(), String> {
    let v = value;
    if let Sel::Form = sel {
        return set_form_prop(doc, key, v);
    }
    let Sel::Node(path) = sel else { unreachable!() };
    // Имя проверяем до заимствования узла: нужен весь документ.
    if key == "w.name" {
        return rename_widget(doc, path, v);
    }
    if key == "w.link" && !v.trim().is_empty() {
        let me = doc.node(path).and_then(|n| n.as_widget()).map(|w| w.kind).ok_or("Это не виджет.")?;
        if !doc.widgets().iter().any(|w| w.name == v.trim() && me.can_link_to(w.kind)) {
            return Err(if me == WidgetKind::Label {
                format!("Нет виджета «{}» (подписывать можно всё, кроме подписей, списков и историй).", v.trim())
            } else {
                format!("Нет строки ввода «{}» (InputLine или InputLong).", v.trim())
            });
        }
    }
    if key == "w.command" && !BUILTIN_COMMANDS.iter().any(|b| b.0 == v.trim()) && !is_command_name(v.trim()) {
        return Err("Команда — OK, CANCEL, YES, NO, CLOSE, HELP или своя: CM_ и заглавные латинские буквы (CM_SAVE).".into());
    }
    let n = doc.node_mut(path).ok_or("Узел не найден.")?;
    match key {
        "layout.kind" => {
            if let NodeKind::Layout { kind, .. } = &mut n.kind {
                *kind = LayoutKind::from_key(v).ok_or("Нет такой раскладки.")?;
            }
        }
        "layout.spacing" => {
            if let NodeKind::Layout { spacing, .. } = &mut n.kind {
                *spacing = opt_in(v, 0, 20)?;
            }
        }
        "layout.margins" => {
            let m = ints(v, 4)?;
            if m.iter().any(|x| !(0..=20).contains(x)) {
                return Err("Поля — от 0 до 20.".into());
            }
            if let NodeKind::Layout { margins, .. } = &mut n.kind {
                *margins = [m[0] as i32, m[1] as i32, m[2] as i32, m[3] as i32];
            }
        }
        "layout.columns" => {
            if let NodeKind::Layout { columns, .. } = &mut n.kind {
                *columns = int_in(v, 1, 20)? as usize;
            }
        }
        "stretch.factor" => n.kind = NodeKind::Stretch(int_in(v, 1, 100)? as u16),
        "space.size" => n.kind = NodeKind::Space(int_in(v, 0, 100)? as i32),
        "item.stretch" => n.item.stretch = int_in(v, 0, 100)? as u16,
        "item.expand" => n.item.expand = v == "да",
        "item.align_h" => n.item.align_h = align_of(v).ok_or("Нет такого выравнивания.")?,
        "item.align_v" => n.item.align_v = align_of(v).ok_or("Нет такого выравнивания.")?,
        "item.min_w" => n.item.min_w = opt_in(v, 0, 250)?,
        "item.min_h" => n.item.min_h = opt_in(v, 0, 100)?,
        "item.fixed_w" => n.item.fixed_w = opt_in(v, 0, 250)?,
        "item.fixed_h" => n.item.fixed_h = opt_in(v, 0, 100)?,
        "item.cell" => {
            n.item.cell = if v.trim().is_empty() {
                None
            } else {
                let x = ints(v, 2)?;
                if x.iter().any(|a| !(0..=50).contains(a)) {
                    return Err("Строка и столбец — от 0 до 50.".into());
                }
                Some((x[0] as usize, x[1] as usize))
            }
        }
        "item.span" => {
            let x = ints(v, 2)?;
            if x.iter().any(|a| !(1..=20).contains(a)) {
                return Err("Строк и столбцов — от 1 до 20.".into());
            }
            n.item.span = (x[0] as usize, x[1] as usize);
        }
        "item.wide" => n.item.wide = v == "да",
        _ => set_widget_prop(n.as_widget_mut().ok_or("Это не виджет.")?, key, v)?,
    }
    Ok(())
}

/// Поменять свойство самой формы.
fn set_form_prop(doc: &mut FormDoc, key: &str, v: &str) -> Result<(), String> {
    match key {
        "form.name" => {
            if !is_type_name(v.trim()) {
                return Err("Имя типа — латиницей, с заглавной буквы, без пробелов: LoginDialog.".into());
            }
            doc.name = v.trim().to_string();
        }
        "form.title" => doc.title = v.to_string(),
        "form.kind" => doc.kind = if v == "Window" { FormKind::Window } else { FormKind::Dialog },
        "form.width" => doc.size.0 = int_in(v, 16, 250)? as i32,
        "form.height" => doc.size.1 = int_in(v, 6, 100)? as i32,
        "form.auto_size" => doc.auto_size = v == "да",
        "form.command_base" => doc.command_base = int_in(v, 100, 250)? as u16,
        _ => return Err(format!("Нет свойства {}.", key)),
    }
    Ok(())
}

/// Переименовать виджет: имя проверяется по всему документу.
fn rename_widget(doc: &mut FormDoc, path: &[usize], v: &str) -> Result<(), String> {
    let new = v.trim();
    let old = doc.node(path).and_then(|n| n.as_widget()).map(|w| w.name.clone()).ok_or("Это не виджет.")?;
    if new == old {
        return Ok(());
    }
    if !is_ident(new) {
        return Err("Имя — латиницей в нижнем регистре, цифры и _, не ключевое слово Rust: user_name.".into());
    }
    if doc.widgets().iter().any(|w| w.name == new) {
        return Err(format!("Имя «{}» уже занято.", new));
    }
    doc.rename(&old, new);
    Ok(())
}

/// Поменять свойство виджета.
fn set_widget_prop(w: &mut Widget, key: &str, v: &str) -> Result<(), String> {
    match key {
        "w.text" => {
            if w.kind == WidgetKind::TimePicker && !valid_time(v) {
                return Err("Нужно время ЧЧ:ММ:СС от 00:00:00 до 23:59:59.".into());
            }
            if w.kind == WidgetKind::DurationEdit && !valid_duration(v, w.min as u64, w.max as u64) {
                return Err("Нужна длительность ЧЧ:ММ:СС в заданном диапазоне.".into());
            }
            w.text = if w.kind.multiline_text() { v.replace("\\n", "\n") } else { v.to_string() };
        }
        "w.link" => w.link = v.trim().to_string(),
        "w.command" => w.command = v.trim().to_string(),
        "w.default" => w.default = v == "да",
        "w.max_len" => w.max_len = int_in(v, 1, 255)? as usize,
        "w.items" => {
            let l = list(v);
            if l.is_empty() {
                return Err("Нужен хотя бы один пункт.".into());
            }
            if l.len() > 32 && matches!(w.kind, WidgetKind::CheckBoxes | WidgetKind::RadioButtons) {
                return Err("Не больше 32 пунктов.".into());
            }
            if w.kind == WidgetKind::MultiCheckBoxes {
                check_states(l.len(), &w.states)?;
            }
            w.items = l;
        }
        "w.max" => {
            let m = match w.kind {
                WidgetKind::Slider | WidgetKind::SpinBox => int_in(v, -NUM, NUM)?,
                WidgetKind::InputLong => int_in(v, i32::MIN as i64, u32::MAX as i64)?,
                WidgetKind::LogView => int_in(v, 1, LOG_MAX)?,
                WidgetKind::DurationEdit => int_in(v, 0, NUM)?,
                _ => int_in(v, 1, NUM)?,
            };
            if matches!(w.kind, WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::InputLong) && m <= w.min {
                return Err(format!("Максимум должен быть больше минимума ({}).", w.min));
            }
            if w.kind == WidgetKind::DurationEdit && m < w.min {
                return Err("Максимум меньше минимума.".into());
            }
            w.max = m;
        }
        "w.min" => {
            let m = match w.kind {
                WidgetKind::Slider | WidgetKind::SpinBox => int_in(v, -NUM, NUM)?,
                WidgetKind::DurationEdit => int_in(v, 0, NUM)?,
                _ => int_in(v, i32::MIN as i64, u32::MAX as i64)?,
            };
            if m > w.max || (m == w.max && w.kind != WidgetKind::DurationEdit) {
                return Err(format!("Минимум должен быть меньше максимума ({}).", w.max));
            }
            w.min = m;
        }
        "w.max_bytes" => w.max_bytes = int_in(v, 1, LOG_MAX)?,
        "w.history_id" => w.history_id = int_in(v, 0, u16::MAX as i64)? as u16,
        "w.states" => {
            check_states(w.items.len(), v)?;
            w.states = v.to_string();
        }
        "w.tone" => w.tone = int_in(v, 0, 4)? as u8,
        "w.vertical" => w.vertical = v == "да",
        "w.double" => w.double = v == "да",
        "w.to_frame" => w.to_frame = v == "да",
        "w.class" => {}
        _ => return Err(format!("Нет свойства {}.", key)),
    }
    if w.kind == WidgetKind::DurationEdit && matches!(key, "w.min" | "w.max") {
        if let Some(value) = tvision::parse_duration(&w.text) {
            w.text = tvision::format_duration(std::time::Duration::from_secs(value.as_secs().clamp(w.min as u64, w.max as u64)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> FormDoc {
        let mut d = FormDoc::new("T");
        let g = d.insert(&[], Node::layout(LayoutKind::Grid));
        d.insert(&g, Node::widget(Widget::new(WidgetKind::Button, "b")));
        let f = d.insert(&[], Node::layout(LayoutKind::Form));
        d.insert(&f, Node::widget(Widget::new(WidgetKind::Label, "l")));
        d.insert(&f, Node::widget(Widget::new(WidgetKind::InputLine, "i")));
        d
    }

    #[test]
    fn lists_depend_on_place() {
        let d = doc();
        let keys = |s: Sel| props(&d, &s).into_iter().map(|p| p.key).collect::<Vec<_>>();
        assert!(keys(Sel::Node(vec![0, 0])).contains(&"item.cell"), "в сетке — клетка");
        assert!(keys(Sel::Node(vec![1, 1])).contains(&"item.wide"), "в форме — на всю ширину");
        assert!(!keys(Sel::Node(vec![])).contains(&"item.stretch"), "у корня места в родителе нет");
        assert!(keys(Sel::Form).contains(&"form.title"));
    }

    #[test]
    fn set_and_validate() {
        let mut d = doc();
        let b = Sel::Node(vec![0, 0]);
        set_prop(&mut d, &b, "w.text", "~С~охранить").unwrap();
        set_prop(&mut d, &b, "w.command", "CM_SAVE").unwrap();
        assert!(set_prop(&mut d, &b, "w.command", "save").is_err());
        set_prop(&mut d, &b, "item.span", "1, 2").unwrap();
        assert_eq!(d.node(&[0, 0]).unwrap().item.span, (1, 2));
        assert!(set_prop(&mut d, &b, "item.span", "0, 2").is_err());
        // Переименование меняет и ссылки подписей.
        set_prop(&mut d, &Sel::Node(vec![1, 0]), "w.link", "i").unwrap();
        set_prop(&mut d, &Sel::Node(vec![1, 1]), "w.name", "login").unwrap();
        assert_eq!(d.node(&[1, 0]).unwrap().as_widget().unwrap().link, "login");
        assert!(set_prop(&mut d, &Sel::Node(vec![1, 1]), "w.name", "b").unwrap_err().contains("занято"));
        assert!(set_prop(&mut d, &Sel::Node(vec![1, 0]), "w.link", "nobody").is_err());
        // Числа и пусто.
        set_prop(&mut d, &b, "item.min_w", "12").unwrap();
        set_prop(&mut d, &b, "item.min_w", "").unwrap();
        assert_eq!(d.node(&[0, 0]).unwrap().item.min_w, None);
        assert!(set_prop(&mut d, &Sel::Form, "form.width", "5").is_err());
        set_prop(&mut d, &Sel::Node(vec![]), "layout.margins", "2, 1, 2, 0").unwrap();
        assert!(set_prop(&mut d, &Sel::Form, "form.name", "bad name").is_err());
    }

    #[test]
    fn new_widget_props() {
        let mut d = FormDoc::new("T");
        let col = d.insert(&[], Node::layout(LayoutKind::VBox));
        let input = d.insert(&col, Node::widget(Widget::new(WidgetKind::InputLong, "n")));
        let slider = d.insert(&input, Node::widget(Widget::new(WidgetKind::Slider, "s")));
        let combo = d.insert(&slider, Node::widget(Widget::new(WidgetKind::Combo, "c")));
        let multi = d.insert(&combo, Node::widget(Widget::new(WidgetKind::MultiCheckBoxes, "m")));
        let md = d.insert(&multi, Node::widget(Widget::new(WidgetKind::Markdown, "md")));
        let keys = |d: &FormDoc, p: &[usize]| props(d, &Sel::Node(p.to_vec())).into_iter().map(|p| p.key).collect::<Vec<_>>();
        assert!(keys(&d, &slider).contains(&"w.min") && keys(&d, &combo).contains(&"w.link") && keys(&d, &multi).contains(&"w.states"));
        // Минимум меньше максимума.
        let s = Sel::Node(slider.clone());
        set_prop(&mut d, &s, "w.min", "-10").unwrap();
        assert!(set_prop(&mut d, &s, "w.max", "-10").is_err());
        assert!(set_prop(&mut d, &s, "w.min", "100").is_err());
        set_prop(&mut d, &s, "w.max", "10").unwrap();
        // Список — только к строке ввода.
        let c = Sel::Node(combo.clone());
        set_prop(&mut d, &c, "w.link", "n").unwrap();
        assert!(set_prop(&mut d, &c, "w.link", "s").unwrap_err().contains("строки ввода"));
        // Значки состояний и число пунктов.
        let m = Sel::Node(multi.clone());
        assert!(set_prop(&mut d, &m, "w.states", "x").is_err());
        set_prop(&mut d, &m, "w.states", "-+?x").unwrap();
        let many = (0..17).map(|i| format!("п{}", i)).collect::<Vec<_>>().join(";");
        assert!(set_prop(&mut d, &m, "w.items", &many).is_err(), "17 пунктов × 2 бита > 32");
        // Markdown: \n в свойствах — перевод строки.
        set_prop(&mut d, &Sel::Node(md.clone()), "w.text", "# А\\nБ").unwrap();
        assert_eq!(d.node(&md).unwrap().as_widget().unwrap().text, "# А\nБ");
        // Журнал: пределы записей и байт.
        let log = d.insert(&md, Node::widget(Widget::new(WidgetKind::LogView, "log")));
        let l = Sel::Node(log.clone());
        set_prop(&mut d, &l, "w.max", "500").unwrap();
        set_prop(&mut d, &l, "w.max_bytes", "65536").unwrap();
        assert!(set_prop(&mut d, &l, "w.max_bytes", "0").is_err());
        let w = d.node(&log).unwrap().as_widget().unwrap();
        assert_eq!((w.max, w.max_bytes), (500, 65536));
        assert!(d.problems().is_empty(), "{:?}", d.problems());
    }

    #[test]
    fn time_and_duration_properties_validate_and_roundtrip() {
        let mut d = FormDoc::new("Clock");
        let time = d.insert(&[], Node::widget(Widget::new(WidgetKind::TimePicker, "time")));
        let duration = d.insert(&[], Node::widget(Widget::new(WidgetKind::DurationEdit, "duration")));
        let t = Sel::Node(time.clone());
        let before = d.clone();
        assert!(set_prop(&mut d, &t, "w.text", "24:00:00").is_err());
        assert_eq!(d, before);
        set_prop(&mut d, &t, "w.text", "23:59:59").unwrap();
        let s = Sel::Node(duration.clone());
        set_prop(&mut d, &s, "w.max", "60").unwrap();
        assert_eq!(d.node(&duration).unwrap().as_widget().unwrap().text, "00:01:00");
        set_prop(&mut d, &s, "w.min", "30").unwrap();
        assert!(set_prop(&mut d, &s, "w.max", "29").is_err());
        assert_eq!(d.node(&duration).unwrap().as_widget().unwrap().max, 60);
        let before = d.clone();
        assert!(set_prop(&mut d, &s, "w.text", "00:00:20").is_err());
        assert_eq!(d, before);
        assert!(d.problems().is_empty());
        assert_eq!(FormDoc::parse(&d.to_text()).unwrap(), d);
    }

    #[test]
    fn enter_cycles() {
        let pr = Prop { key: "x", label: "", value: "да".into(), kind: PropKind::Bool };
        assert_eq!(next_value(&pr).as_deref(), Some("нет"));
        let pr = Prop { key: "x", label: "", value: "Grid".into(), kind: PropKind::Choice(vec!["HBox", "VBox", "Grid", "Form"]) };
        assert_eq!(next_value(&pr).as_deref(), Some("Form"));
        let pr = Prop { key: "x", label: "", value: "1".into(), kind: PropKind::Text };
        assert_eq!(next_value(&pr), None);
    }
}
