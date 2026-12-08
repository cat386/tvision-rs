//! `TDirListBox` и `TChDirDialog`: дерево каталогов и смена каталога.

use super::*;

/// Дерево каталогов (`TDirListBox`): корень, путь до текущего каталога
/// и его подкаталоги.
pub struct DirListBox {
    pub lb: ListBox,
    /// Полные пути элементов.
    pub paths: Vec<PathBuf>,
    /// Текущий каталог (`dir`).
    pub dir: PathBuf,
    /// Номер элемента текущего каталога (`cur`).
    pub cur: usize,
    pub activated: bool,
}

impl DirListBox {
    pub fn new(bounds: Rect, scroll: Option<ViewId>) -> Self {
        DirListBox { lb: ListBox::new(bounds, 1, scroll), paths: Vec::new(), dir: PathBuf::new(), cur: 0, activated: false }
    }

    /// Построить дерево для каталога (`newDirectory` / `showDirs`).
    pub fn new_directory(&mut self, dir: &Path) {
        let dir = normalize(&crate::widgets::editor::absolute(dir));
        let mut items = Vec::new();
        let mut paths = Vec::new();
        // Путь до текущего каталога: «└─┬» у каждого уровня.
        let comps: Vec<PathBuf> = dir.ancestors().map(|p| p.to_path_buf()).collect::<Vec<_>>().into_iter().rev().collect();
        for (i, p) in comps.iter().enumerate() {
            let name = if i == 0 { p.display().to_string() } else { p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() };
            let indent = " ".repeat(i * 2);
            let prefix = if i == 0 { "" } else { "└─┬" };
            items.push(format!("{}{}{}", indent, prefix, name));
            paths.push(p.clone());
        }
        let cur = comps.len().saturating_sub(1);
        // Подкаталоги текущего.
        let mut subs: Vec<String> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| !n.starts_with('.'))
                    .collect()
            })
            .unwrap_or_default();
        subs.sort();
        let indent = " ".repeat(comps.len() * 2);
        for (i, s) in subs.iter().enumerate() {
            let mark = if i + 1 == subs.len() { "└──" } else { "├──" };
            items.push(format!("{}{}{}", indent, mark, s));
            paths.push(dir.join(s));
        }
        self.lb.set_items(items);
        self.paths = paths;
        self.dir = dir;
        self.cur = cur;
        self.lb.focus_item(cur);
    }

    pub fn focused_path(&self) -> Option<&PathBuf> {
        self.paths.get(self.lb.focused)
    }
}

impl View for DirListBox {
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING
    }
    crate::impl_view_basics_field!(lb);

    fn draw(&self, dc: &mut DrawCtx) {
        self.lb.draw(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.lb.palette()
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        self.lb.set_state(flag, enable);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        if let Event::MouseDown(m) = ev {
            if m.double {
                self.activated = true;
            }
        }
        self.lb.handle_event(ev, ctx);
    }
}

/// Диалог смены каталога (`TChDirDialog`).
pub struct ChDirDialog {
    pub dlg: Dialog,
    input_id: ViewId,
    list_id: ViewId,
    ok_id: ViewId,
}

/// Флаги `TChDirDialog`.
pub mod cd {
    pub const NORMAL: u16 = 0x0000;
    /// Не читать текущий каталог при создании.
    pub const NO_LOAD_DIR: u16 = 0x0001;
    pub const HELP_BUTTON: u16 = 0x0002;
    /// Кнопка «Диск…»: на Windows есть всегда, флаг — и в других системах.
    pub const DRIVE_BUTTON: u16 = 0x0004;
}

impl ChDirDialog {
    /// Аналог `TChDirDialog(options, histId)`.
    pub fn new(options: u16, hist_id: u16) -> Self {
        let mut dlg = Dialog::new(Rect::new(16, 2, 64, 20), tr("Change Directory"));
        dlg.win.group.vs.options |= of::CENTERED;
        let mut il = InputLine::new(Rect::new(3, 3, 30, 4), 260);
        il.history_id = Some(hist_id);
        let input_id = dlg.add(il);
        dlg.add(Label::new(Rect::new(2, 2, 19, 3), tr("Directory ~n~ame"), Some(input_id)));
        dlg.add(History::new(Rect::new(30, 3, 33, 4), input_id, hist_id));
        let sb = dlg.add(ScrollBar::new(Rect::new(32, 6, 33, 16)));
        let list_id = dlg.add(DirListBox::new(Rect::new(3, 6, 32, 16), Some(sb)));
        dlg.add(Label::new(Rect::new(2, 5, 20, 6), tr("Directory ~t~ree"), Some(list_id)));
        let ok_id = dlg.add(Button::new(Rect::new(35, 6, 45, 8), "O~K~", cm::OK, bf::DEFAULT));
        dlg.add(Button::new(Rect::new(35, 9, 45, 11), tr("~C~hdir"), cm::CHANGE_DIR, bf::NORMAL));
        dlg.add(Button::new(Rect::new(35, 12, 45, 14), tr("~R~evert"), cm::REVERT, bf::NORMAL));
        if options & cd::HELP_BUTTON != 0 {
            dlg.add(Button::new(Rect::new(35, 15, 45, 17), tr("Help"), cm::HELP, bf::NORMAL));
        }
        // «Диск…» — рядом со строкой ввода.
        if drive_button_wanted(options & cd::DRIVE_BUTTON != 0) {
            dlg.add(Button::new(Rect::new(35, 3, 45, 5), tr(FileDialogText::DRIVE), cm::CHANGE_DRIVE, bf::NORMAL));
        }
        dlg.select(input_id);
        let mut d = ChDirDialog { dlg, input_id, list_id, ok_id };
        if options & cd::NO_LOAD_DIR == 0 {
            d.set_up_dialog();
        }
        d
    }

    /// Заполнить строку и дерево текущим каталогом (`setUpDialog`).
    fn set_up_dialog(&mut self) {
        let cur = std::env::current_dir().unwrap_or_default();
        if let Some(l) = self.dlg.win.group.find_mut::<DirListBox>(self.list_id) {
            l.new_directory(&cur);
        }
        if let Some(il) = self.dlg.win.group.find_mut::<InputLine>(self.input_id) {
            il.set_text(&cur.display().to_string());
        }
    }

    /// Выбранный в строке ввода каталог.
    pub fn directory(&self) -> PathBuf {
        let t = self.dlg.win.group.find::<InputLine>(self.input_id).map(|i| i.text()).unwrap_or_default();
        normalize(&crate::widgets::editor::absolute(Path::new(t.trim())))
    }
}

impl View for ChDirDialog {
    crate::impl_group_basics!(dlg.win.group);

    crate::view::impl_window_wrapper!(dialog dlg);

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.dlg.handle_event(ev, ctx);
        if ev.command() == Some(cm::CHANGE_DRIVE) {
            ctx.exec(Box::new(DriveDialog::new(&available_roots(), &self.directory())), Some(self.dlg.win.group.vs.id), 0);
            ev.clear();
            return;
        }
        let activated = self.dlg.win.group.find_mut::<DirListBox>(self.list_id).map(|l| std::mem::take(&mut l.activated)).unwrap_or(false);
        let cmd = ev.command();
        if activated || cmd == Some(cm::CHANGE_DIR) || cmd == Some(cm::REVERT) {
            let target = match cmd {
                Some(cm::REVERT) => std::env::current_dir().unwrap_or_default(),
                Some(cm::CHANGE_DIR) => {
                    // Переход по выбранному в дереве каталогу.
                    match self.dlg.win.group.find::<DirListBox>(self.list_id).and_then(|l| l.focused_path().cloned()) {
                        Some(p) => p,
                        None => self.directory(),
                    }
                }
                _ => match self.dlg.win.group.find::<DirListBox>(self.list_id).and_then(|l| l.focused_path().cloned()) {
                    Some(p) => p,
                    None => return,
                },
            };
            if let Some(l) = self.dlg.win.group.find_mut::<DirListBox>(self.list_id) {
                l.new_directory(&target);
            }
            if let Some(il) = self.dlg.win.group.find_mut::<InputLine>(self.input_id) {
                il.set_text(&target.display().to_string());
            }
            if cmd.is_some() {
                ev.clear();
            }
        }
        // Кнопка OK доступна всегда.
        let _ = self.ok_id;
    }

    /// Выбран диск — дерево и строка ввода переходят в его корень.
    fn exec_result(&mut self, _tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if let Some(root) = drive_choice(command, view) {
            if let Some(l) = self.dlg.win.group.find_mut::<DirListBox>(self.list_id) {
                l.new_directory(&root);
            }
            if let Some(il) = self.dlg.win.group.find_mut::<InputLine>(self.input_id) {
                il.set_text(&root.display().to_string());
            }
            ctx.focus(self.list_id);
        }
    }

    /// `TChDirDialog::valid`: на OK — сменить текущий каталог программы.
    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        if command != cm::OK {
            return true;
        }
        let dir = self.directory();
        match std::env::set_current_dir(&dir) {
            Ok(()) => true,
            Err(_) => {
                let d = build_message_box(
                    Rect::new(0, 0, 50, 9),
                    &format!("{} '{}'", tr("Invalid directory:"), dir.display()),
                    mf::ERROR | mf::OK_BUTTON,
                );
                ctx.exec(Box::new(d), None, 0);
                ctx.focus(self.input_id);
                false
            }
        }
    }
}
