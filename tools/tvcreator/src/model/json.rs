//! Чтение и запись узлов в JSON.

use super::*;

const TVCREATOR_NUM_LIMIT: i64 = 1_000_000_000;

pub(super) fn align_key(a: Alignment) -> &'static str {
    match a {
        Alignment::Fill => "fill",
        Alignment::Start => "start",
        Alignment::Center => "center",
        Alignment::End => "end",
    }
}

pub fn align_from(s: &str) -> Option<Alignment> {
    match s {
        "fill" => Some(Alignment::Fill),
        "start" => Some(Alignment::Start),
        "center" => Some(Alignment::Center),
        "end" => Some(Alignment::End),
        _ => None,
    }
}

pub(super) fn node_to_json(n: &Node) -> Json {
    let mut o: Vec<(&str, Json)> = Vec::new();
    match &n.kind {
        NodeKind::Layout { kind, spacing, margins, columns } => {
            o.push(("type", Json::from_str(kind.key())));
            if let Some(s) = spacing {
                o.push(("spacing", Json::from_i64(*s as i64)));
            }
            if *margins != [0; 4] {
                o.push(("margins", Json::Arr(margins.iter().map(|m| Json::from_i64(*m as i64)).collect())));
            }
            if *kind == LayoutKind::Grid {
                o.push(("columns", Json::from_i64(*columns as i64)));
            }
        }
        NodeKind::Widget(w) => {
            o.push(("type", Json::from_str(w.kind.key())));
            o.push(("name", Json::from_str(&w.name)));
            match w.kind {
                WidgetKind::Label => {
                    o.push(("text", Json::from_str(&w.text)));
                    if !w.link.is_empty() {
                        o.push(("link", Json::from_str(&w.link)));
                    }
                }
                WidgetKind::StaticText => o.push(("text", Json::from_str(&w.text))),
                WidgetKind::Badge => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("tone", Json::from_i64(w.tone as i64)));
                }
                WidgetKind::SearchField => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("max_len", Json::from_i64(w.max_len as i64)));
                }
                WidgetKind::FilePickerField => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("max_len", Json::from_i64(w.max_len as i64)));
                }
                WidgetKind::ValidationSummary => {
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::Hyperlink => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::Timeline => {
                    o.push(("max", Json::from_i64(w.max)));
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::Accordion => {
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::Button => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("command", Json::from_str(&w.command)));
                    if w.default {
                        o.push(("default", Json::Bool(true)));
                    }
                }
                WidgetKind::Switch => {
                    o.push(("text", Json::from_str(&w.text)));
                    if w.default {
                        o.push(("default", Json::Bool(true)));
                    }
                }
                WidgetKind::SegmentedControl => {
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::InputLine => o.push(("max_len", Json::from_i64(w.max_len as i64))),
                WidgetKind::CheckBoxes | WidgetKind::RadioButtons | WidgetKind::ListBox | WidgetKind::Table => {
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::ProgressBar | WidgetKind::Gauge | WidgetKind::Rating => o.push(("max", Json::from_i64(w.max))),
                WidgetKind::Line => {
                    for (k, v) in [("vertical", w.vertical), ("double", w.double), ("to_frame", w.to_frame)] {
                        if v {
                            o.push((k, Json::Bool(true)));
                        }
                    }
                }
                WidgetKind::Slider | WidgetKind::SpinBox => {
                    o.push(("min", Json::from_i64(w.min)));
                    o.push(("max", Json::from_i64(w.max)));
                }
                WidgetKind::InputLong => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("max_len", Json::from_i64(w.max_len as i64)));
                    o.push(("min", Json::from_i64(w.min)));
                    o.push(("max", Json::from_i64(w.max)));
                }
                WidgetKind::Combo => {
                    o.push(("link", Json::from_str(&w.link)));
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::History => {
                    o.push(("link", Json::from_str(&w.link)));
                    o.push(("history_id", Json::from_i64(w.history_id as i64)));
                }
                WidgetKind::MultiCheckBoxes => {
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                    o.push(("states", Json::from_str(&w.states)));
                }
                WidgetKind::BarChart => o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect()))),
                WidgetKind::Markdown | WidgetKind::Spinner | WidgetKind::Breadcrumbs => o.push(("text", Json::from_str(&w.text))),
                WidgetKind::TimePicker => o.push(("text", Json::from_str(&w.text))),
                WidgetKind::DurationEdit => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("min", Json::from_i64(w.min)));
                    o.push(("max", Json::from_i64(w.max)));
                }
                WidgetKind::TreeTable => o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect()))),
                WidgetKind::LogView => {
                    o.push(("max", Json::from_i64(w.max)));
                    o.push(("max_bytes", Json::from_i64(w.max_bytes)));
                }
                WidgetKind::PropertyGrid => o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect()))),
                WidgetKind::HexView => o.push(("text", Json::from_str(&w.text))),
                WidgetKind::DiffView => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("items", Json::Arr(w.items.iter().map(|s| Json::from_str(s)).collect())));
                }
                WidgetKind::DatePicker
                | WidgetKind::Calendar
                | WidgetKind::Memo
                | WidgetKind::TreeView
                | WidgetKind::Outline
                | WidgetKind::Sparkline => {}
            }
        }
        NodeKind::Stretch(f) => {
            o.push(("type", Json::from_str("stretch")));
            o.push(("factor", Json::from_i64(*f as i64)));
        }
        NodeKind::Space(s) => {
            o.push(("type", Json::from_str("space")));
            o.push(("size", Json::from_i64(*s as i64)));
        }
    }
    let it = &n.item;
    if it.stretch > 0 {
        o.push(("stretch", Json::from_i64(it.stretch as i64)));
    }
    if it.expand {
        o.push(("expand", Json::Bool(true)));
    }
    if it.align_h != Alignment::Fill {
        o.push(("align_h", Json::from_str(align_key(it.align_h))));
    }
    if it.align_v != Alignment::Fill {
        o.push(("align_v", Json::from_str(align_key(it.align_v))));
    }
    for (k, v) in [("min_w", it.min_w), ("min_h", it.min_h), ("fixed_w", it.fixed_w), ("fixed_h", it.fixed_h)] {
        if let Some(v) = v {
            o.push((k, Json::from_i64(v as i64)));
        }
    }
    if let Some((r, c)) = it.cell {
        o.push(("cell", Json::Arr(vec![Json::from_i64(r as i64), Json::from_i64(c as i64)])));
    }
    if it.span != (1, 1) {
        o.push(("span", Json::Arr(vec![Json::from_i64(it.span.0 as i64), Json::from_i64(it.span.1 as i64)])));
    }
    if it.wide {
        o.push(("wide", Json::Bool(true)));
    }
    if n.is_layout() {
        o.push(("items", Json::Arr(n.children.iter().map(node_to_json).collect())));
    }
    Json::object(o)
}

pub(super) fn node_from_json(j: &Json) -> Result<Node, String> {
    let t = j.get("type").and_then(Json::as_str).ok_or("У элемента нет \"type\".")?;
    for k in ["align_h", "align_v"] {
        if let Some(v) = j.get(k).and_then(Json::as_str) {
            if align_from(v).is_none() {
                return Err(format!("Неизвестное выравнивание в поле \"{k}\": «{v}»."));
            }
        } else if j.get(k).is_some() {
            return Err(format!("Поле \"{k}\" должно быть строкой."));
        }
    }
    if j.get("expand").is_some() && j.get("expand").and_then(Json::as_bool).is_none() {
        return Err("Поле \"expand\" должно быть логическим (true или false).".into());
    }
    if j.get("wide").is_some() && j.get("wide").and_then(Json::as_bool).is_none() {
        return Err("Поле \"wide\" должно быть логическим (true или false).".into());
    }
    let int = |k: &str| -> Result<Option<i64>, String> {
        match j.get(k) {
            None => Ok(None),
            Some(v) => v.as_i64().map(Some).ok_or_else(|| format!("Поле \"{k}\" должно быть целым числом.")),
        }
    };
    let s = |k: &str| j.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let mut n = if let Some(kind) = LayoutKind::from_key(t) {
        let mut n = Node::layout(kind);
        let m = j.get("margins").and_then(Json::as_array).unwrap_or(&[]);
        let mut margins = [0; 4];
        if j.get("margins").is_some() && m.len() != 4 {
            return Err("Поля раскладки должны содержать ровно четыре числа: слева, сверху, справа, снизу.".into());
        }
        for (i, v) in m.iter().enumerate() {
            let v = v.as_i64().ok_or_else(|| format!("Значение поля раскладки {} должно быть целым числом.", i + 1))?;
            if !(0..=20).contains(&v) {
                return Err("Поля раскладки должны быть в диапазоне от 0 до 20.".into());
            }
            margins[i] = v as i32;
        }
        let spacing = match int("spacing")? {
            Some(v) if !(0..=20).contains(&v) => return Err("Промежуток раскладки должен быть от 0 до 20.".into()),
            Some(v) => Some(v as i32),
            None => None,
        };
        let columns = match int("columns")? {
            Some(v) if !(1..=20).contains(&v) => return Err("Число столбцов сетки должно быть от 1 до 20.".into()),
            Some(v) => v as usize,
            None => 2,
        };
        n.kind = NodeKind::Layout { kind, spacing, margins, columns };
        for c in j.get("items").and_then(Json::as_array).unwrap_or(&[]) {
            n.children.push(node_from_json(c)?);
        }
        n
    } else if let Some(kind) = WidgetKind::from_key(t) {
        let name = s("name");
        if j.get("name").is_some() && j.get("name").and_then(Json::as_str).is_none() {
            return Err("Поле \"name\" виджета должно быть строкой.".into());
        }
        for k in ["text", "command", "link", "states"] {
            if j.get(k).is_some() && j.get(k).and_then(Json::as_str).is_none() {
                return Err(format!("Поле \"{k}\" виджета должно быть строкой."));
            }
        }
        let mut w = Widget::new(kind, &name);
        if j.get("text").is_some() {
            w.text = s("text");
        }
        if j.get("command").is_some() {
            w.command = s("command");
        }
        w.default = match j.get("default") {
            None => false,
            Some(v) => v.as_bool().ok_or("Поле \"default\" должно быть логическим (true или false).")?,
        };
        // Нет в файле — значение по умолчанию для вида (Widget::new).
        if let Some(v) = int("max_len")? {
            if !(1..=1000).contains(&v) {
                return Err("Поле \"max_len\" должно быть от 1 до 1000.".into());
            }
            w.max_len = v as usize;
        }
        if let Some(a) = j.get("items").and_then(Json::as_array) {
            let mut items = Vec::with_capacity(a.len());
            for (i, item) in a.iter().enumerate() {
                items.push(item.as_str().map(str::to_string).ok_or_else(|| format!("Пункт items[{}] должен быть строкой.", i))?);
            }
            w.items = items;
        } else if j.get("items").is_some() {
            return Err("Поле \"items\" должно быть массивом строк.".into());
        }
        w.link = s("link");
        if let Some(v) = int("max")? {
            w.max = v;
        }
        if let Some(v) = int("min")? {
            w.min = v;
        }
        if let Some(v) = int("history_id")? {
            if !(0..=u16::MAX as i64).contains(&v) {
                return Err("Номер истории должен быть от 0 до 65535.".into());
            }
            w.history_id = v as u16;
        }
        if let Some(v) = j.get("states").and_then(Json::as_str) {
            w.states = v.to_string();
        }
        if let Some(v) = int("max_bytes")? {
            if !(1..=LOG_MAX).contains(&v) {
                return Err("Лимит байтов журнала должен быть от 1 до 1_000_000_000.".into());
            }
            w.max_bytes = v;
        }
        if let Some(v) = int("tone")? {
            if !(0..=4).contains(&v) {
                return Err("Оттенок Badge должен быть от 0 до 4.".into());
            }
            w.tone = v as u8;
        }
        let flag = |k: &str| -> Result<bool, String> {
            match j.get(k) {
                None => Ok(false),
                Some(v) => v.as_bool().ok_or_else(|| format!("Поле \"{k}\" должно быть логическим (true или false).")),
            }
        };
        w.vertical = flag("vertical")?;
        w.double = flag("double")?;
        w.to_frame = flag("to_frame")?;
        match kind {
            WidgetKind::ProgressBar | WidgetKind::Gauge => {
                if w.max < 1 || w.max > LOG_MAX {
                    return Err("Максимум полосы или индикатора должен быть от 1 до 1_000_000_000.".into());
                }
            }
            WidgetKind::Rating => {
                if !(1..=10).contains(&w.max) {
                    return Err("Максимум оценки должен быть от 1 до 10.".into());
                }
            }
            WidgetKind::Slider | WidgetKind::SpinBox => {
                if w.min < -TVCREATOR_NUM_LIMIT
                    || w.min > TVCREATOR_NUM_LIMIT
                    || w.max < -TVCREATOR_NUM_LIMIT
                    || w.max > TVCREATOR_NUM_LIMIT
                    || w.max <= w.min
                {
                    return Err(
                        "Минимум и максимум ползунка должны находиться в пределах ±1_000_000_000 и максимум должен быть больше минимума.".into()
                    );
                }
            }
            WidgetKind::InputLong => {
                if w.min < i32::MIN as i64 || w.max > u32::MAX as i64 || w.max <= w.min {
                    return Err("Диапазон числового поля имеет неверные границы.".into());
                }
            }
            WidgetKind::LogView => {
                if !(1..=LOG_MAX).contains(&w.max) {
                    return Err("Лимит записей журнала должен быть от 1 до 1_000_000_000.".into());
                }
            }
            WidgetKind::DurationEdit => {
                if w.min < 0 || w.max < w.min || w.max > TVCREATOR_NUM_LIMIT {
                    return Err("Диапазон длительности должен быть от 0 до 1_000_000_000 секунд.".into());
                }
            }
            WidgetKind::History => {}
            _ => {}
        }
        let mut n = Node::widget(w);
        n.item = ItemProps::default(); // уточнения — только из файла
        n
    } else if t == "stretch" {
        {
            let factor = int("factor")?.unwrap_or(1);
            if !(1..=100).contains(&factor) {
                return Err("Коэффициент пружины должен быть от 1 до 100.".into());
            }
            Node::stretch(factor as u16)
        }
    } else if t == "space" {
        {
            let size = int("size")?.unwrap_or(1);
            if !(0..=100).contains(&size) {
                return Err("Размер промежутка должен быть от 0 до 100.".into());
            }
            Node::space(size as i32)
        }
    } else {
        return Err(format!("Неизвестный тип элемента «{}».", t));
    };
    let it = &mut n.item;
    it.stretch = {
        let stretch = int("stretch")?.unwrap_or(0);
        if !(0..=100).contains(&stretch) {
            return Err("Растяжение элемента должно быть от 0 до 100.".into());
        }
        stretch as u16
    };
    it.expand = j.get("expand").and_then(Json::as_bool).unwrap_or(false);
    it.align_h = align_from(&s("align_h")).unwrap_or(Alignment::Fill);
    it.align_v = align_from(&s("align_v")).unwrap_or(Alignment::Fill);
    for (name, target, max) in [
        ("min_w", &mut it.min_w, 250i64),
        ("min_h", &mut it.min_h, 100i64),
        ("fixed_w", &mut it.fixed_w, 250i64),
        ("fixed_h", &mut it.fixed_h, 100i64),
    ] {
        if let Some(v) = int(name)? {
            if !(0..=max).contains(&v) {
                return Err(format!("Свойство \"{name}\" должно быть от 0 до {max}."));
            }
            *target = Some(v as i32);
        }
    }
    let pair = |k: &str| -> Result<Option<(usize, usize)>, String> {
        let Some(a) = j.get(k) else { return Ok(None) };
        let a = a.as_array().ok_or_else(|| format!("Поле \"{k}\" должно быть массивом из двух целых чисел."))?;
        if a.len() != 2 {
            return Err(format!("Поле \"{k}\" должно содержать ровно два целых числа."));
        }
        let r = a[0].as_i64().ok_or_else(|| format!("Первое значение \"{k}\" должно быть целым числом."))?;
        let c = a[1].as_i64().ok_or_else(|| format!("Второе значение \"{k}\" должно быть целым числом."))?;
        if !(0..=50).contains(&r) || !(0..=50).contains(&c) {
            return Err(format!("Значения \"{k}\" должны быть от 0 до 50."));
        }
        Ok(Some((r as usize, c as usize)))
    };
    it.cell = pair("cell")?;
    if let Some((r, c)) = pair("span")? {
        if !(1..=20).contains(&r) || !(1..=20).contains(&c) {
            return Err("Размер span должен быть от 1 до 20 по каждой оси.".into());
        }
        it.span = (r, c);
    } else {
        it.span = (1, 1);
    }
    it.wide = j.get("wide").and_then(Json::as_bool).unwrap_or(false);
    Ok(n)
}
