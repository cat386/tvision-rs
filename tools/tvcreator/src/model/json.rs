//! Чтение и запись узлов в JSON.

use super::*;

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
                WidgetKind::Button => {
                    o.push(("text", Json::from_str(&w.text)));
                    o.push(("command", Json::from_str(&w.command)));
                    if w.default {
                        o.push(("default", Json::Bool(true)));
                    }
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
    let int = |k: &str| j.get(k).and_then(Json::as_i64);
    let s = |k: &str| j.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let mut n = if let Some(kind) = LayoutKind::from_key(t) {
        let mut n = Node::layout(kind);
        let m = j.get("margins").and_then(Json::as_array).unwrap_or(&[]);
        let mut margins = [0; 4];
        for (i, v) in m.iter().take(4).enumerate() {
            margins[i] = v.as_i64().unwrap_or(0) as i32;
        }
        n.kind = NodeKind::Layout { kind, spacing: int("spacing").map(|v| v as i32), margins, columns: int("columns").unwrap_or(2).max(1) as usize };
        for c in j.get("items").and_then(Json::as_array).unwrap_or(&[]) {
            n.children.push(node_from_json(c)?);
        }
        n
    } else if let Some(kind) = WidgetKind::from_key(t) {
        let name = s("name");
        let mut w = Widget::new(kind, &name);
        if j.get("text").is_some() {
            w.text = s("text");
        }
        if j.get("command").is_some() {
            w.command = s("command");
        }
        w.default = j.get("default").and_then(Json::as_bool).unwrap_or(false);
        // Нет в файле — значение по умолчанию для вида (Widget::new).
        if let Some(v) = int("max_len") {
            w.max_len = v.clamp(1, 1000) as usize;
        }
        if let Some(a) = j.get("items").and_then(Json::as_array) {
            w.items = a.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        }
        w.link = s("link");
        if let Some(v) = int("max") {
            w.max = v;
        }
        if let Some(v) = int("min") {
            w.min = v;
        }
        if let Some(v) = int("history_id") {
            w.history_id = v.clamp(0, u16::MAX as i64) as u16;
        }
        if let Some(v) = j.get("states").and_then(Json::as_str) {
            w.states = v.to_string();
        }
        if let Some(v) = int("max_bytes") {
            w.max_bytes = v.max(1);
        }
        if kind == WidgetKind::LogView {
            w.max = w.max.clamp(1, LOG_MAX);
            w.max_bytes = w.max_bytes.clamp(1, LOG_MAX);
        }
        if kind == WidgetKind::DurationEdit {
            (w.min, w.max) = duration_bounds(w.min, w.max);
        }
        let flag = |k: &str| j.get(k).and_then(Json::as_bool).unwrap_or(false);
        w.vertical = flag("vertical");
        w.double = flag("double");
        w.to_frame = flag("to_frame");
        let mut n = Node::widget(w);
        n.item = ItemProps::default(); // уточнения — только из файла
        n
    } else if t == "stretch" {
        Node::stretch(int("factor").unwrap_or(1).clamp(1, 100) as u16)
    } else if t == "space" {
        Node::space(int("size").unwrap_or(1).clamp(0, 100) as i32)
    } else {
        return Err(format!("Неизвестный тип элемента «{}».", t));
    };
    let it = &mut n.item;
    it.stretch = int("stretch").unwrap_or(0).clamp(0, 100) as u16;
    it.expand = j.get("expand").and_then(Json::as_bool).unwrap_or(false);
    it.align_h = align_from(&s("align_h")).unwrap_or(Alignment::Fill);
    it.align_v = align_from(&s("align_v")).unwrap_or(Alignment::Fill);
    it.min_w = int("min_w").map(|v| v as i32);
    it.min_h = int("min_h").map(|v| v as i32);
    it.fixed_w = int("fixed_w").map(|v| v as i32);
    it.fixed_h = int("fixed_h").map(|v| v as i32);
    let pair = |k: &str| -> Option<(usize, usize)> {
        let a = j.get(k)?.as_array()?;
        Some((a.first()?.as_i64()?.max(0) as usize, a.get(1)?.as_i64()?.max(0) as usize))
    };
    it.cell = pair("cell");
    it.span = pair("span").map(|(r, c)| (r.max(1), c.max(1))).unwrap_or((1, 1));
    it.wide = j.get("wide").and_then(Json::as_bool).unwrap_or(false);
    Ok(n)
}
