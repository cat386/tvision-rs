//! Методы документа формы: обход, вставка, удаление, переименование, проверка, файл.

use super::*;

impl FormDoc {
    /// Пустая форма: диалог с вертикальной раскладкой.
    pub fn new(name: &str) -> FormDoc {
        let mut root = Node::layout(LayoutKind::VBox);
        if let NodeKind::Layout { margins, .. } = &mut root.kind {
            *margins = [1, 1, 1, 0];
        }
        FormDoc {
            name: name.to_string(), title: "Форма".into(), kind: FormKind::Dialog, size: (40, 12), auto_size: true, command_base: 100, root
        }
    }

    // ---------- навигация ----------

    /// Узел по пути (`[]` — корневая раскладка).
    pub fn node(&self, path: &[usize]) -> Option<&Node> {
        let mut n = &self.root;
        for &i in path {
            n = n.children.get(i)?;
        }
        Some(n)
    }

    pub fn node_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        let mut n = &mut self.root;
        for &i in path {
            n = n.children.get_mut(i)?;
        }
        Some(n)
    }

    /// Все узлы в порядке обхода (родитель раньше детей): (путь, узел).
    pub fn walk(&self) -> Vec<(Vec<usize>, &Node)> {
        fn go<'a>(n: &'a Node, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, &'a Node)>) {
            out.push((path.clone(), n));
            for (i, c) in n.children.iter().enumerate() {
                path.push(i);
                go(c, path, out);
                path.pop();
            }
        }
        let mut out = Vec::new();
        go(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// Все виджеты в порядке обхода (это и порядок Tab).
    pub fn widgets(&self) -> Vec<&Widget> {
        self.walk().into_iter().filter_map(|(_, n)| n.as_widget()).collect()
    }

    /// Путь виджета по имени.
    pub fn find_widget(&self, name: &str) -> Option<Vec<usize>> {
        self.walk().into_iter().find(|(_, n)| n.as_widget().is_some_and(|w| w.name == name)).map(|(p, _)| p)
    }

    /// Свободное имя: `button1`, `button2`…
    pub fn unique_name(&self, prefix: &str) -> String {
        let names: Vec<String> = self.widgets().iter().map(|w| w.name.clone()).collect();
        (1..).map(|i| format!("{}{}", prefix, i)).find(|n| !names.contains(n)).unwrap()
    }

    // ---------- правка ----------

    /// Вставить узел: в выбранную раскладку последним, а если выбран не
    /// контейнер — сразу после него. Возвращает путь нового узла.
    pub fn insert(&mut self, selected: &[usize], node: Node) -> Vec<usize> {
        let selected: &[usize] = if self.node(selected).is_some() { selected } else { &[] };
        let into_self = self.node(selected).is_none_or(|n| n.is_layout());
        if into_self {
            let parent = self.node_mut(selected).expect("узел");
            parent.children.push(node);
            let mut p = selected.to_vec();
            p.push(parent.children.len() - 1);
            p
        } else {
            let (parent_path, idx) = selected.split_at(selected.len() - 1);
            let at = idx[0] + 1;
            let parent = self.node_mut(parent_path).expect("родитель");
            parent.children.insert(at, node);
            let mut p = parent_path.to_vec();
            p.push(at);
            p
        }
    }

    /// Удалить узел (корень удалить нельзя). Возвращает путь, который
    /// разумно выбрать после удаления.
    pub fn remove(&mut self, path: &[usize]) -> Option<Vec<usize>> {
        if path.is_empty() {
            return None;
        }
        let (pp, idx) = path.split_at(path.len() - 1);
        let parent = self.node_mut(pp)?;
        if idx[0] >= parent.children.len() {
            return None;
        }
        parent.children.remove(idx[0]);
        let n = parent.children.len();
        let mut next = pp.to_vec();
        if n > 0 {
            next.push(idx[0].min(n - 1));
        }
        Some(next)
    }

    /// Сдвинуть узел среди соседей (`-1` — выше, `+1` — ниже).
    pub fn shift(&mut self, path: &[usize], delta: i32) -> Option<Vec<usize>> {
        let (pp, idx) = path.split_last().map(|(i, p)| (p, *i))?;
        let parent = self.node_mut(pp)?;
        let to = idx as i32 + delta;
        if to < 0 || to as usize >= parent.children.len() {
            return None;
        }
        parent.children.swap(idx, to as usize);
        let mut p = pp.to_vec();
        p.push(to as usize);
        Some(p)
    }

    /// Обернуть узел в новую раскладку (как «Lay out horizontally» в Qt).
    pub fn wrap(&mut self, path: &[usize], kind: LayoutKind) -> Vec<usize> {
        let mut lay = Node::layout(kind);
        if path.is_empty() {
            let old = std::mem::replace(&mut self.root, lay);
            self.root.children.push(old);
            return vec![];
        }
        let n = self.node_mut(path).expect("узел");
        let old = std::mem::replace(n, Node::layout(kind));
        lay = old;
        // Уточнения размера переходят к обёртке: место в родителе то же.
        let item = std::mem::take(&mut lay.item);
        let n = self.node_mut(path).unwrap();
        n.item = item;
        n.children.push(lay);
        path.to_vec()
    }

    /// Переименовать виджет и все ссылки подписей на него.
    pub fn rename(&mut self, old: &str, new: &str) {
        fn go(n: &mut Node, old: &str, new: &str) {
            if let Some(w) = n.as_widget_mut() {
                if w.name == old {
                    w.name = new.to_string();
                }
                if w.link == old {
                    w.link = new.to_string();
                }
            }
            for c in &mut n.children {
                go(c, old, new);
            }
        }
        go(&mut self.root, old, new);
    }

    /// Проблемы формы, из-за которых код не соберётся или поведёт себя
    /// странно: повторяющиеся имена, подписи без цели…
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !is_type_name(&self.name) {
            out.push(format!("Имя формы «{}» должно быть именем типа Rust: латиница, с заглавной буквы.", self.name));
        }
        let ws = self.widgets();
        for (i, w) in ws.iter().enumerate() {
            if !is_ident(&w.name) {
                out.push(format!("Имя «{}» не годится для переменной Rust.", w.name));
            }
            if ws[..i].iter().any(|x| x.name == w.name) {
                out.push(format!("Имя «{}» встречается дважды.", w.name));
            }
            if w.kind == WidgetKind::Label && !w.link.is_empty() && !ws.iter().any(|x| x.name == w.link && w.kind.can_link_to(x.kind)) {
                out.push(format!("Подпись «{}» ссылается на несуществующий виджет «{}».", w.name, w.link));
            }
            if matches!(w.kind, WidgetKind::Combo | WidgetKind::History) && !ws.iter().any(|x| x.name == w.link && w.kind.can_link_to(x.kind)) {
                out.push(format!("«{}» не связан со строкой ввода (свойство «Строка ввода»).", w.name));
            }
            if w.kind == WidgetKind::MultiCheckBoxes {
                if let Err(e) = check_states(w.items.len(), &w.states) {
                    out.push(format!("«{}»: {}", w.name, e));
                }
            }
            if w.kind == WidgetKind::Button && command_value(self, &w.command).is_none() {
                out.push(format!("Кнопка «{}»: команда «{}» — нужна OK, CANCEL, YES, NO, CLOSE, HELP или своя CM_ИМЯ.", w.name, w.command));
            }
            if w.kind == WidgetKind::TimePicker && w.text.parse::<tvision::TimeOfDay>().is_err() {
                out.push(format!("«{}»: нужно время ЧЧ:ММ:СС от 00:00:00 до 23:59:59.", w.name));
            }
            if w.kind == WidgetKind::DurationEdit
                && !tvision::parse_duration(&w.text)
                    .is_some_and(|d| w.min >= 0 && w.max >= w.min && (w.min as u64..=w.max as u64).contains(&d.as_secs()))
            {
                out.push(format!("«{}»: нужна длительность ЧЧ:ММ:СС в заданном диапазоне.", w.name));
            }
        }
        out
    }

    // ---------- файл ----------

    pub fn to_json(&self) -> Json {
        Json::object(vec![
            ("tvcreator", Json::from_i64(FORMAT_VERSION)),
            ("name", Json::from_str(&self.name)),
            ("title", Json::from_str(&self.title)),
            ("kind", Json::from_str(if self.kind == FormKind::Dialog { "dialog" } else { "window" })),
            ("size", Json::Arr(vec![Json::from_i64(self.size.0 as i64), Json::from_i64(self.size.1 as i64)])),
            ("auto_size", Json::Bool(self.auto_size)),
            ("command_base", Json::from_i64(self.command_base as i64)),
            ("layout", node_to_json(&self.root)),
        ])
    }

    /// Текст файла `.tvui`.
    pub fn to_text(&self) -> String {
        self.to_json().pretty() + "\n"
    }

    pub fn from_json(j: &Json) -> Result<FormDoc, String> {
        if j.get("tvcreator").and_then(Json::as_i64).is_none() {
            return Err("Это не файл формы TVCreator (нет ключа \"tvcreator\").".into());
        }
        let s = |k: &str, d: &str| j.get(k).and_then(Json::as_str).unwrap_or(d).to_string();
        let size = j.get("size").and_then(Json::as_array).unwrap_or(&[]);
        let root = match j.get("layout") {
            Some(l) => node_from_json(l)?,
            None => Node::layout(LayoutKind::VBox),
        };
        if !root.is_layout() {
            return Err("Корень формы должен быть раскладкой (hbox, vbox, grid, form).".into());
        }
        Ok(FormDoc {
            name: s("name", "Form1"),
            title: s("title", ""),
            kind: if s("kind", "dialog") == "window" { FormKind::Window } else { FormKind::Dialog },
            size: (size.first().and_then(Json::as_i64).unwrap_or(40) as i32, size.get(1).and_then(Json::as_i64).unwrap_or(12) as i32),
            auto_size: j.get("auto_size").and_then(Json::as_bool).unwrap_or(true),
            command_base: j.get("command_base").and_then(Json::as_i64).unwrap_or(100).clamp(100, 250) as u16,
            root,
        })
    }

    pub fn parse(text: &str) -> Result<FormDoc, String> {
        let j = parse_json(text).map_err(|e| e.to_string())?;
        FormDoc::from_json(&j)
    }

    pub fn load(path: &std::path::Path) -> Result<FormDoc, String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        FormDoc::parse(&t).map_err(|e| format!("{}: {}", path.display(), e))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        tvision::fileops::write_atomic(path, self.to_text()).map_err(|e| format!("Не удалось записать {}:\n{}", path.display(), e))
    }
}
