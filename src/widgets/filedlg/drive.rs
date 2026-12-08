//! Выбор диска (корня файловой системы).

use super::*;

/// Показывать ли кнопку «Диск…»: на Windows — всегда, иначе — по флагу.
pub(super) fn drive_button_wanted(flag: bool) -> bool {
    cfg!(windows) || flag
}

/// Корень пути: `C:\` для `C:\work\a.txt`, `/` для `/home/a`.
pub fn root_of(p: &Path) -> PathBuf {
    p.ancestors().filter(|a| !a.as_os_str().is_empty()).last().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(MAIN_SEPARATOR.to_string()))
}

/// Номер диска, на котором лежит `path`: самый длинный из корней, с
/// которого путь начинается (`/media/usb/a` — `/media/usb`, а не `/`).
pub fn current_drive(roots: &[PathBuf], path: &Path) -> Option<usize> {
    roots.iter().enumerate().filter(|(_, r)| path.starts_with(r)).max_by_key(|(_, r)| r.as_os_str().len()).map(|(i, _)| i)
}

/// Надпись диска в списке: `C:` для `C:\`, остальное — путь целиком.
pub(super) fn drive_label(p: &Path) -> String {
    let s = p.display().to_string();
    let t = s.trim_end_matches(['\\', '/']);
    if t.len() == 2 && t.ends_with(':') {
        t.to_string()
    } else {
        s
    }
}

/// Корень выбранного диска из закрытого [`DriveDialog`].
pub(super) fn drive_choice(command: u16, view: Box<dyn View>) -> Option<PathBuf> {
    if command != cm::OK {
        return None;
    }
    view.into_any().downcast::<DriveDialog>().ok().and_then(|d| d.selection())
}

/// Выбор диска (кнопка «Диск…» файловых диалогов): список дисков, курсор —
/// на текущем; Enter или двойной щелчок — выбрать.
pub struct DriveDialog {
    pub dlg: Dialog,
    list_id: ViewId,
    /// Корни дисков в порядке списка.
    pub roots: Vec<PathBuf>,
}

impl DriveDialog {
    /// Диалог для дисков `roots`; курсор — на диске, где лежит `current`.
    pub fn new(roots: &[PathBuf], current: &Path) -> DriveDialog {
        let labels: Vec<String> = roots.iter().map(|r| drive_label(r)).collect();
        let w = labels.iter().map(|l| crate::text::cstr_width(l) as i32).max().unwrap_or(2).clamp(12, 50) + 6;
        let rows = (roots.len() as i32).clamp(1, 12);
        let title = tr("Drive");
        let w = w.max(crate::text::cstr_width(title) as i32 + 10);
        let mut dlg = Dialog::new(Rect::new(0, 0, w, rows + 5), title);
        dlg.win.group.vs.options |= of::CENTERED;
        let mut list = ListBox::new(Rect::new(2, 2, w - 2, rows + 2), 1, None);
        let focused = current_drive(roots, current).unwrap_or(0);
        list.set_items(labels);
        list.focus_item(focused);
        let list_id = dlg.add(list);
        // Невидимая кнопка по умолчанию: Enter в списке — OK.
        let mut ok = Button::new(Rect::new(0, 0, 0, 0), "O~K~", cm::OK, bf::DEFAULT);
        ok.vs.options &= !of::SELECTABLE;
        dlg.add(ok);
        dlg.select(list_id);
        DriveDialog { dlg, list_id, roots: roots.to_vec() }
    }

    /// Выбранный диск.
    pub fn selection(&self) -> Option<PathBuf> {
        let i = self.dlg.win.group.find::<ListBox>(self.list_id)?.focused;
        self.roots.get(i).cloned()
    }
}

impl View for DriveDialog {
    crate::impl_group_basics!(dlg.win.group);

    crate::view::impl_window_wrapper!(dialog dlg);

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.dlg.handle_event(ev, ctx);
        // Двойной щелчок по диску — выбрать.
        if let Event::Broadcast(m) = ev {
            if m.command == cm::LIST_ITEM_SELECTED && matches!(m.info, Info::Id(id) if id == self.list_id) {
                ctx.end_modal(cm::OK);
                ev.clear();
            }
        }
    }
}
