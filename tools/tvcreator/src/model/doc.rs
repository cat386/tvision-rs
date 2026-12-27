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
        self.issues().into_iter().map(|p| p.message).collect()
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
        match j.get("tvcreator").and_then(Json::as_i64) {
            None => return Err("Это не файл формы TVCreator (нет ключа \"tvcreator\").".into()),
            Some(v) if v != FORMAT_VERSION => {
                return Err(format!("Неподдерживаемая версия формы TVCreator: {v}. Поддерживается только версия {}.", FORMAT_VERSION));
            }
            Some(_) => {}
        }
        let s = |k: &str, d: &str| -> Result<String, String> {
            match j.get(k) {
                None => Ok(d.to_string()),
                Some(v) => v.as_str().map(str::to_string).ok_or_else(|| format!("Поле \"{k}\" должно быть строкой.")),
            }
        };
        let size = match j.get("size") {
            None => &[][..],
            Some(v) => v.as_array().ok_or("Поле \"size\" должно быть массивом из двух целых чисел.")?,
        };
        let root = match j.get("layout") {
            Some(l) => node_from_json(l)?,
            None => Node::layout(LayoutKind::VBox),
        };
        if !root.is_layout() {
            return Err("Корень формы должен быть раскладкой (hbox, vbox, grid, form).".into());
        }
        let (width, height) = if size.is_empty() {
            (40i64, 12i64)
        } else {
            if size.len() != 2 {
                return Err("Поле \"size\" должно содержать ровно ширину и высоту.".into());
            }
            let width = size.first().and_then(Json::as_i64).ok_or("Ширина формы должна быть целым числом.")?;
            let height = size.get(1).and_then(Json::as_i64).ok_or("Высота формы должна быть целым числом.")?;
            (width, height)
        };
        if !(16..=250).contains(&width) {
            return Err("Ширина формы должна быть в диапазоне от 16 до 250.".into());
        }
        if !(6..=100).contains(&height) {
            return Err("Высота формы должна быть в диапазоне от 6 до 100.".into());
        }
        Ok(FormDoc {
            name: s("name", "Form1")?,
            title: s("title", "")?,
            kind: match s("kind", "dialog")?.as_str() {
                "dialog" => FormKind::Dialog,
                "window" => FormKind::Window,
                kind => return Err(format!("Неизвестный вид формы «{kind}» (ожидается \"dialog\" или \"window\").")),
            },
            size: (width as i32, height as i32),
            auto_size: match j.get("auto_size") {
                None => true,
                Some(v) => v.as_bool().ok_or("Поле \"auto_size\" должно быть логическим (true или false).")?,
            },
            command_base: match j.get("command_base") {
                None => 100,
                Some(v) => {
                    let value = v.as_i64().ok_or("Поле \"command_base\" должно быть целым числом.")?;
                    if !(100..=250).contains(&value) {
                        return Err("Поле \"command_base\" должно быть от 100 до 250.".into());
                    }
                    value as u16
                }
            },
            root,
        })
    }

    pub fn parse(text: &str) -> Result<FormDoc, String> {
        let j = parse_json(text).map_err(|e| e.to_string())?;
        FormDoc::from_json(&j)
    }

    pub fn load(path: &std::path::Path) -> Result<FormDoc, String> {
        Self::load_with_text(path).map(|(doc, _)| doc)
    }

    pub(crate) fn load_with_text(path: &std::path::Path) -> Result<(FormDoc, String), String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let doc = FormDoc::parse(&t).map_err(|e| format!("{}: {}", path.display(), e))?;
        Ok((doc, t))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        tvision::fileops::write_atomic(path, self.to_text()).map_err(|e| format!("Не удалось записать {}:\n{}", path.display(), e))
    }
}
