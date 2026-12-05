//! Диалоги поиска и замены (из примера TVEDIT оригинала).

use crate::event::cm;
use crate::geometry::Rect;
use crate::locale::tr;
use crate::text::char_width;
use crate::view::{Value, View};
use crate::widgets::button::{bf, Button};
use crate::widgets::cluster::Cluster;
use crate::widgets::dialog::Dialog;
use crate::widgets::inputline::InputLine;
use crate::widgets::statictext::Label;

use super::buffer::TAB_SIZE;

/// Диалог «Find». Данные: [текст, флажки].
pub fn find_dialog(find: &str, flags: u16) -> Dialog {
    let mut d = Dialog::centered(38, 12, tr("Find"));
    let mut il = InputLine::new(Rect::new(3, 3, 32, 4), 80);
    il.history_id = Some(10);
    let il = d.add(il);
    d.add(Label::new(Rect::new(2, 2, 15, 3), tr("~T~ext to find"), Some(il)));
    d.add(crate::widgets::history::History::new(Rect::new(32, 3, 35, 4), il, 10));
    d.add(Cluster::check_boxes(Rect::new(3, 5, 35, 7), &[tr("~C~ase sensitive"), tr("~W~hole words only")]));
    d.add(Button::new(Rect::new(14, 9, 24, 11), tr("O~K~"), cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(26, 9, 36, 11), tr("Cancel"), cm::CANCEL, bf::NORMAL));
    d.set_data(&Value::List(vec![Value::Str(find.into()), Value::U32((flags & 3) as u32)]));
    d.select(il);
    d
}

/// Диалог «Replace». Данные: [что, на что, флажки].
pub fn replace_dialog(find: &str, replace: &str, flags: u16) -> Dialog {
    let mut d = Dialog::centered(40, 16, tr("Replace"));
    let mut il = InputLine::new(Rect::new(3, 3, 34, 4), 80);
    il.history_id = Some(10);
    let il = d.add(il);
    d.add(Label::new(Rect::new(2, 2, 15, 3), tr("~T~ext to find"), Some(il)));
    d.add(crate::widgets::history::History::new(Rect::new(34, 3, 37, 4), il, 10));
    let mut il2 = InputLine::new(Rect::new(3, 6, 34, 7), 80);
    il2.history_id = Some(11);
    let il2 = d.add(il2);
    d.add(Label::new(Rect::new(2, 5, 16, 6), tr("~N~ew text"), Some(il2)));
    d.add(crate::widgets::history::History::new(Rect::new(34, 6, 37, 7), il2, 11));
    d.add(Cluster::check_boxes(
        Rect::new(3, 8, 37, 12),
        &[tr("~C~ase sensitive"), tr("~W~hole words only"), tr("~P~rompt on replace"), tr("~R~eplace all")],
    ));
    d.add(Button::new(Rect::new(17, 13, 27, 15), tr("O~K~"), cm::OK, bf::DEFAULT));
    d.add(Button::new(Rect::new(28, 13, 38, 15), tr("Cancel"), cm::CANCEL, bf::NORMAL));
    d.set_data(&Value::List(vec![Value::Str(find.into()), Value::Str(replace.into()), Value::U32((flags & 0x0F) as u32)]));
    d.select(il);
    d
}

/// Ширина строки на экране (с табуляциями) — для внешних пользователей.
pub fn display_width(s: &str) -> usize {
    let mut x = 0;
    for c in s.chars() {
        x += if c == '\t' { TAB_SIZE - x % TAB_SIZE } else { char_width(c).max(1) };
    }
    x
}
