//! Общие диалоги выбора и многострочной правки для среды.
use super::*;

struct ChoiceDialog {
    dialog: Dialog,
    list: ViewId,
}

impl View for ChoiceDialog {
    tvision::impl_group_basics!(dialog.win.group);
    fn as_window(&self) -> Option<&Window> {
        Some(&self.dialog.win)
    }
    fn as_window_mut(&mut self) -> Option<&mut Window> {
        Some(&mut self.dialog.win)
    }
    fn palette(&self) -> &'static [u8] {
        self.dialog.palette()
    }
    fn draw(&self, dc: &mut DrawCtx) {
        self.dialog.draw(dc);
    }
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        let focused = self.dialog.win.group.current.and_then(|i| self.dialog.win.group.children.get(i)).is_some_and(|v| v.vs().id == self.list);
        let accept = focused && matches!(ev, Event::KeyDown(k) if k.mods == Mods::NONE && matches!(k.key, Key::Enter | Key::Char(' ')));
        let double = matches!(ev, Event::MouseDown(m) if m.double && self.dialog.win.group.child(self.list).is_some_and(|v| v.vs().bounds().contains(self.dialog.win.group.vs.make_local(m.pos))));
        if accept {
            ctx.post_command(cm::OK, Info::None);
            ev.clear();
        } else {
            self.dialog.handle_event(ev, ctx);
            if double {
                ctx.post_command(cm::OK, Info::None);
            }
        }
    }
}

pub(super) fn choose(app: &mut Program, title: &str, items: &[String], focused: usize) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let ext = app.desktop().group.vs.size;
    let (w, h) = ((ext.x - 4).clamp(20, 72), (ext.y - 2).clamp(8, 22));
    let mut d = Dialog::centered(w, h, title);
    let scroll = d.add(ScrollBar::new(Rect::new(w - 3, 1, w - 2, h - 4)));
    let mut list = ListBox::new(Rect::new(2, 1, w - 3, h - 4), 1, Some(scroll));
    list.set_items(items.to_vec());
    list.focus_item(focused);
    let id = d.add(list);
    d.add(Button::new(Rect::new(w - 27, h - 3, w - 15, h - 1), "~В~ыбрать", cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(w - 14, h - 3, w - 2, h - 1), "~О~тмена", cm::CANCEL, 0));
    d.select(id);
    let (cmd, d) = app.exec_dialog(ChoiceDialog { dialog: d, list: id });
    (cmd == cm::OK).then(|| d.dialog.win.group.find::<ListBox>(id).map(|l| l.focused)).flatten()
}

pub(super) fn edit_text(app: &mut Program, title: &str, value: &str) -> Option<String> {
    let ext = app.desktop().group.vs.size;
    let (w, h) = ((ext.x - 4).clamp(20, 74), (ext.y - 2).clamp(9, 24));
    let mut d = Dialog::centered(w, h, title);
    d.add(StaticText::new(Rect::new(2, 1, w - 2, 2), "Tab — кнопки, Esc — отмена"));
    let v = d.add(ScrollBar::new(Rect::new(w - 3, 2, w - 2, h - 4)));
    let hs = d.add(ScrollBar::new(Rect::new(2, h - 4, w - 3, h - 3)));
    let mut memo = Memo::new(Rect::new(2, 2, w - 3, h - 4), Some(hs), Some(v));
    memo.editor.set_text(value);
    let id = d.add(memo);
    d.add(Button::new(Rect::new(w - 27, h - 3, w - 15, h - 1), "~П~рименить", cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(w - 14, h - 3, w - 2, h - 1), "~О~тмена", cm::CANCEL, 0));
    d.select(id);
    let (cmd, d) = app.exec_dialog(d);
    (cmd == cm::OK).then(|| d.win.group.find::<Memo>(id).map(|m| m.editor.text())).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvision::platform::HeadlessBackend;
    #[test]
    fn chooser_accepts_list_activation_and_memo_keeps_multiline() {
        let mut backend = HeadlessBackend::new(80, 25);
        backend.push_key(KeyEvent::new(Key::Char(' '), Mods::NONE));
        let mut app = Program::new(Box::new(backend), None, None);
        assert_eq!(choose(&mut app, "Выбор", &["A".into(), "B".into()], 1), Some(1));
        let mut backend = HeadlessBackend::new(80, 25);
        backend.push_key(KeyEvent::new(Key::Tab, Mods::NONE));
        backend.push_key(kb::ENTER);
        let mut app = Program::new(Box::new(backend), None, None);
        let original = "A; B\nе\u{301}👩🏽‍💻\nC\\nD";
        assert_eq!(edit_text(&mut app, "Текст", original), Some(original.into()));
    }
}
