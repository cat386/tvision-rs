//! `TFileList`: список файлов и каталогов.

use super::*;

/// Список файлов в два столбца с поиском по первым буквам
/// (`TFileList` + `TSortedListBox`).
pub struct FileList {
    pub lb: ListBox,
    pub entries: Vec<FileEntry>,
    /// Набранный префикс для поиска (`searchPos`), без таймаута.
    search: TypeAhead,
    /// Двойной щелчок по элементу (диалог превращает его в OK).
    pub activated: bool,
}

impl FileList {
    pub fn new(bounds: Rect, scroll: Option<ViewId>) -> Self {
        FileList { lb: ListBox::new(bounds, 2, scroll), entries: Vec::new(), search: TypeAhead::new(None), activated: false }
    }

    pub fn set_entries(&mut self, entries: Vec<FileEntry>) {
        self.lb.set_items(entries.iter().map(|e| e.display()).collect());
        self.entries = entries;
        self.search.clear();
    }

    pub fn focused_entry(&self) -> Option<&FileEntry> {
        self.entries.get(self.lb.focused)
    }
}

impl View for FileList {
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
        match ev {
            Event::MouseDown(m) if m.double => {
                self.activated = true;
            }
            Event::KeyDown(k) if self.lb.vs.is_focused() => {
                // Поиск по первым буквам (`TSortedListBox::handleEvent`).
                if let Some(c) = k.text_char() {
                    if c != ' ' {
                        let s = self.search.push(c).to_lowercase();
                        if let Some(i) = self.entries.iter().position(|e| e.name.to_lowercase().starts_with(&s)) {
                            self.lb.focus_item(i);
                        } else {
                            self.search.pop();
                        }
                        ev.clear();
                        return;
                    }
                } else if k.key == Key::Backspace && !self.search.is_empty() {
                    self.search.pop();
                    ev.clear();
                    return;
                } else {
                    self.search.clear();
                }
            }
            _ => {}
        }
        self.lb.handle_event(ev, ctx);
    }
}
