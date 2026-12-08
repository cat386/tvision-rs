//! `TFileDialog`: диалог «Открыть» / «Сохранить».

use super::*;

/// Диалог выбора файла (`TFileDialog`).
///
/// ```ignore
/// let d = FileDialog::new("*.txt", "Open a file", "~N~ame", fd::OPEN_BUTTON, 100);
/// let (cmd, d) = app.exec_dialog(d);
/// if cmd != cm::CANCEL { println!("{}", d.file_name().display()); }
/// ```
pub struct FileDialog {
    pub dlg: Dialog,
    /// Шаблон имён (`wildCard`).
    pub wildcard: String,
    /// Текущий каталог диалога (`directory`).
    pub directory: PathBuf,
    name_id: ViewId,
    list_id: ViewId,
    info_id: ViewId,
    /// Последний элемент списка, отражённый в строке ввода и панели сведений.
    last_focused: Option<(usize, usize)>,
    /// Размер уже подогнан под экран.
    sized: bool,
}

impl FileDialog {
    /// Аналог `TFileDialog(wildCard, title, inputName, options, histId)`.
    pub fn new(wildcard: &str, title: &str, input_name: &str, options: u16, hist_id: u16) -> Self {
        let mut dlg = Dialog::new(Rect::new(15, 1, 64, 20), title);
        dlg.win.group.vs.options |= of::CENTERED;
        dlg.win.flags |= wf::GROW;

        let mut name = InputLine::new(Rect::new(3, 3, 31, 4), 260);
        name.vs.grow_mode = gf::GROW_HI_X;
        name.history_id = Some(hist_id);
        name.set_text(wildcard);
        let name_id = dlg.add(name);
        dlg.add(Label::new(Rect::new(2, 2, 3 + crate::text::cstr_width(input_name) as i32, 3), input_name, Some(name_id)));
        let mut h = History::new(Rect::new(31, 3, 34, 4), name_id, hist_id);
        h.vs.grow_mode = gf::GROW_LO_X | gf::GROW_HI_X;
        dlg.add(h);

        let sb = dlg.add(ScrollBar::new(Rect::new(3, 14, 34, 15)));
        let mut list = FileList::new(Rect::new(3, 6, 34, 14), Some(sb));
        list.lb.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let list_id = dlg.add(list);
        dlg.add(Label::new(Rect::new(2, 5, 8, 6), tr(FileDialogText::FILES), Some(list_id)));

        // Кнопки справа, первая — по умолчанию.
        let mut opt = bf::DEFAULT;
        let mut r = Rect::new(35, 3, 46, 5);
        let add_button = |dlg: &mut Dialog, r: &mut Rect, text: &str, cmd: u16, flags: u8| {
            let mut b = Button::new(*r, text, cmd, flags);
            b.vs.grow_mode = gf::GROW_LO_X | gf::GROW_HI_X;
            dlg.add(b);
            *r = r.moved(0, 3);
        };
        if options & fd::OPEN_BUTTON != 0 {
            add_button(&mut dlg, &mut r, tr(FileDialogText::OPEN), cm::FILE_OPEN, opt);
            opt = bf::NORMAL;
        }
        if options & fd::OK_BUTTON != 0 {
            add_button(&mut dlg, &mut r, tr(FileDialogText::OK), cm::FILE_OPEN, opt);
            opt = bf::NORMAL;
        }
        if options & fd::REPLACE_BUTTON != 0 {
            add_button(&mut dlg, &mut r, tr(FileDialogText::REPLACE), cm::FILE_REPLACE, opt);
            opt = bf::NORMAL;
        }
        if options & fd::CLEAR_BUTTON != 0 {
            add_button(&mut dlg, &mut r, tr(FileDialogText::CLEAR), cm::FILE_CLEAR, opt);
        }
        add_button(&mut dlg, &mut r, tr(FileDialogText::CANCEL), cm::CANCEL, bf::NORMAL);
        if drive_button_wanted(options & fd::DRIVE_BUTTON != 0) {
            add_button(&mut dlg, &mut r, tr(FileDialogText::DRIVE), cm::CHANGE_DRIVE, bf::NORMAL);
        }
        if options & fd::HELP_BUTTON != 0 {
            add_button(&mut dlg, &mut r, tr(FileDialogText::HELP), cm::HELP, bf::NORMAL);
        }

        let mut info = FileInfoPane::new(Rect::new(1, 16, 48, 18));
        info.vs.grow_mode = gf::GROW_ALL & !gf::GROW_LO_X;
        let info_id = dlg.add(info);
        dlg.select(name_id);

        let mut d = FileDialog {
            dlg,
            wildcard: wildcard.to_string(),
            directory: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            name_id,
            list_id,
            info_id,
            last_focused: None,
            sized: false,
        };
        if options & fd::NO_LOAD_DIR == 0 {
            d.read_directory();
        }
        d
    }

    /// Перечитать каталог (`readDirectory`).
    pub fn read_directory(&mut self) {
        let entries = read_directory(&self.directory, &self.wildcard);
        if let Some(l) = self.dlg.win.group.find_mut::<FileList>(self.list_id) {
            l.set_entries(entries);
        }
        self.last_focused = None;
        let path = format!("{}{}", self.dir_with_sep(), self.wildcard);
        if let Some(p) = self.dlg.win.group.find_mut::<FileInfoPane>(self.info_id) {
            p.path = path;
        }
        self.sync_focus();
    }

    fn dir_with_sep(&self) -> String {
        let mut s = self.directory.display().to_string();
        if !s.ends_with(MAIN_SEPARATOR) {
            s.push(MAIN_SEPARATOR);
        }
        s
    }

    /// Выбранный элемент списка → строка ввода и панель сведений
    /// (то, что в C++ делал `cmFileFocused`).
    fn sync_focus(&mut self) {
        let (entry, key) = match self.dlg.win.group.find::<FileList>(self.list_id) {
            Some(l) => (l.focused_entry().cloned(), (l.lb.focused, l.entries.len())),
            None => return,
        };
        if self.last_focused == Some(key) {
            return;
        }
        self.last_focused = Some(key);
        if let Some(p) = self.dlg.win.group.find_mut::<FileInfoPane>(self.info_id) {
            p.entry = entry.clone();
        }
        // Строка ввода меняется, только если она не в фокусе.
        let wild = self.wildcard.clone();
        if let (Some(e), Some(il)) = (entry, self.dlg.win.group.find_mut::<InputLine>(self.name_id)) {
            if !il.vs.is_selected() {
                let text = if e.is_dir { format!("{}{}{}", e.name, MAIN_SEPARATOR, wild) } else { e.name };
                il.set_text(&text);
                il.select_all(false);
            }
        }
    }

    /// Полное имя выбранного файла (`getFileName`).
    pub fn file_name(&self) -> PathBuf {
        let text = self.dlg.win.group.find::<InputLine>(self.name_id).map(|i| i.text()).unwrap_or_default();
        let t = text.trim();
        let mut p = if Path::new(t).is_absolute() { PathBuf::from(t) } else { self.directory.join(t) };
        // Без имени файла — подставляем шаблон.
        if t.is_empty() || t.ends_with('/') || t.ends_with(MAIN_SEPARATOR) {
            p = p.join(&self.wildcard);
        }
        normalize(&p)
    }

    /// Сообщение об ошибке и фокус в строку ввода.
    fn error(&mut self, ctx: &mut Ctx, what: &str, name: &Path) {
        let d = build_message_box(Rect::new(0, 0, 50, 9), &format!("{}: '{}'", what, name.display()), mf::ERROR | mf::OK_BUTTON);
        ctx.exec(Box::new(d), None, 0);
        ctx.focus(self.name_id);
    }
}

/// Убирает `.` и `..` из пути без обращения к файловой системе.
pub fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl View for FileDialog {
    crate::impl_group_core!(dlg.win.group);

    crate::view::impl_window_wrapper!(dialog dlg);

    fn size_limits(&self, owner: Point) -> (Point, Point) {
        (Point::new(49, 19), owner)
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        // При первом показе подгоняем размер под экран (как в конструкторе C++).
        if !self.sized && ev.broadcast().map(|m| m.command) == Some(cm::COMMAND_SET_CHANGED) {
            self.sized = true;
            let screen = ctx.screen_size;
            let owner = ctx.owner_size();
            let mut size = self.dlg.win.group.vs.size;
            if screen.x > 90 {
                size.x = 79;
            } else if screen.x > 63 {
                size.x = screen.x - 14;
            }
            if screen.y > 34 {
                size.y = 29;
            } else if screen.y > 25 {
                size.y = screen.y - 6;
            }
            size.x = size.x.min(owner.x);
            size.y = size.y.min(owner.y);
            let origin = Point::new((owner.x - size.x) / 2, (owner.y - size.y) / 2);
            self.dlg.win.group.change_bounds(Rect::from_origin_size(origin, size));
        }
        self.dlg.handle_event(ev, ctx);
        match ev.command() {
            Some(c) if matches!(c, cm::FILE_OPEN | cm::FILE_REPLACE | cm::FILE_CLEAR) => {
                ctx.end_modal(c);
                ev.clear();
            }
            Some(cm::CHANGE_DRIVE) => {
                ctx.exec(Box::new(DriveDialog::new(&available_roots(), &self.directory)), Some(self.dlg.win.group.vs.id), 0);
                ev.clear();
            }
            _ => {}
        }
        // Двойной щелчок по файлу = OK (`cmFileDoubleClicked`).
        let activated = self.dlg.win.group.find_mut::<FileList>(self.list_id).map(|l| std::mem::take(&mut l.activated)).unwrap_or(false);
        if activated {
            ctx.post_command(cm::OK, Default::default());
        }
        self.sync_focus();
    }

    /// `TFileDialog::valid`: шаблон или каталог в строке ввода — перейти туда
    /// и остаться в диалоге; имя файла — закрыть диалог.
    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        if command == cm::VALID {
            return true;
        }
        if !self.dlg.valid(command, ctx) {
            return false;
        }
        if command == cm::CANCEL || command == cm::FILE_CLEAR {
            return true;
        }
        let f = self.file_name();
        let fname = f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if is_wild(&fname) {
            let dir = f.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            if dir.is_dir() {
                self.directory = dir;
                self.wildcard = fname;
                if command != cm::FILE_INIT {
                    ctx.focus(self.list_id);
                }
                self.read_directory();
            } else {
                self.error(ctx, tr(FileDialogText::INVALID_DRIVE), &dir);
            }
            false
        } else if f.is_dir() {
            self.directory = f;
            if command != cm::FILE_INIT {
                ctx.focus(self.list_id);
            }
            self.read_directory();
            false
        } else if f.parent().map(|p| p.is_dir()).unwrap_or(false) && !fname.is_empty() {
            true
        } else {
            self.error(ctx, tr(FileDialogText::INVALID_FILE), &f);
            false
        }
    }

    /// Выбран диск — перейти в его корень.
    fn exec_result(&mut self, _tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if let Some(root) = drive_choice(command, view) {
            self.directory = root;
            self.read_directory();
            ctx.focus(self.list_id);
        }
    }

    fn has_data(&self) -> bool {
        true
    }

    /// Данные диалога — полное имя файла (`getData`).
    fn get_data(&self) -> Value {
        Value::Str(self.file_name().display().to_string())
    }

    fn set_data(&mut self, value: &Value) {
        if let Value::Str(s) = value {
            if let Some(il) = self.dlg.win.group.find_mut::<InputLine>(self.name_id) {
                il.set_text(s);
            }
        }
    }
}
