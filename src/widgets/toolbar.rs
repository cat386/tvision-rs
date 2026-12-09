//! Панель инструментов ([`Toolbar`]): ряд кнопок-команд в одну строку.
//!
//! Каждый пункт — короткая надпись с необязательной горячей буквой
//! (`~N~ew`). Щелчок или Enter при выбранном пункте посылает его команду
//! (`post_command`). В оригинальном Turbo Vision панели нет; это расширение
//! для редакторов и TV Studio (рядом с меню).

use crate::drawbuf::DrawBuffer;
use crate::event::{Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::text::{hotkey, same_hotkey, str_width, to_upper};
use crate::view::{default_handle_event, of, Ctx, DrawCtx, Phase, View, ViewState};

pub const TOOLBAR_PALETTE: &[u8] = b"\x06\x07\x08\x09\x1a\x01";

/// Один пункт панели.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarItem {
    pub title: String,
    pub command: u16,
    pub enabled: bool,
}

impl ToolbarItem {
    pub fn new(title: &str, command: u16) -> Self {
        ToolbarItem { title: title.into(), command, enabled: true }
    }

    pub fn disabled(title: &str, command: u16) -> Self {
        ToolbarItem { title: title.into(), command, enabled: false }
    }

    pub fn separator() -> Self {
        ToolbarItem { title: "|".into(), command: 0, enabled: false }
    }

    pub fn is_separator(&self) -> bool {
        self.title == "|"
    }
}

struct ItemGeom {
    x0: i32,
    x1: i32,
    index: usize,
}

/// Горизонтальная панель команд.
pub struct Toolbar {
    pub vs: ViewState,
    items: Vec<ToolbarItem>,
    selected: usize,
}

impl Toolbar {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK | of::PRE_PROCESS | of::POST_PROCESS;
        Toolbar { vs, items: Vec::new(), selected: 0 }
    }

    pub fn with_items(mut self, items: impl Into<Vec<ToolbarItem>>) -> Self {
        self.items = items.into();
        self.selected = Self::first_selectable(&self.items).unwrap_or(0);
        self
    }

    pub fn set_items(&mut self, items: Vec<ToolbarItem>) {
        self.items = items;
        self.selected = Self::first_selectable(&self.items).unwrap_or(0);
    }

    fn first_selectable(items: &[ToolbarItem]) -> Option<usize> {
        items.iter().position(|i| i.enabled && !i.is_separator())
    }

    fn layout(&self) -> Vec<ItemGeom> {
        let mut out = Vec::new();
        let mut x = 0i32;
        let w = self.vs.size.x;
        for (i, it) in self.items.iter().enumerate() {
            if it.is_separator() {
                x += 1;
                continue;
            }
            let label: String = it.title.chars().filter(|&c| c != '~').collect();
            let tw = str_width(&label) as i32 + 2;
            if x + tw > w && x > 0 {
                break;
            }
            out.push(ItemGeom { x0: x, x1: x + tw, index: i });
            x += tw + 1;
        }
        out
    }

    fn item_at(&self, x: i32) -> Option<usize> {
        for g in self.layout() {
            if x >= g.x0 && x < g.x1 {
                return Some(g.index);
            }
        }
        None
    }

    fn activate(&mut self, i: usize, ctx: &mut Ctx) {
        let Some(it) = self.items.get(i) else { return };
        if !it.enabled || it.is_separator() {
            return;
        }
        ctx.post_command(it.command, Info::Id(self.vs.id));
    }

    fn move_sel(&mut self, dir: i32) {
        if self.items.is_empty() {
            return;
        }
        let mut i = self.selected;
        for _ in 0..self.items.len() {
            i = (i as i32 + dir).rem_euclid(self.items.len() as i32) as usize;
            if self.items[i].enabled && !self.items[i].is_separator() {
                self.selected = i;
                return;
            }
        }
    }
}

impl View for Toolbar {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(24, 1))
    }

    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::EXPANDING_H
    }

    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let normal = dc.color(1);
        let hot = dc.color(2);
        let sel = dc.color(3);
        let sep = dc.color(4);
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', normal, w);
        let mut x = 0usize;
        for (i, it) in self.items.iter().enumerate() {
            if x >= w {
                break;
            }
            if it.is_separator() {
                if x > 0 && x < w {
                    b.move_str(x, "│", sep);
                    x += 1;
                }
                continue;
            }
            let label: String = it.title.chars().filter(|&c| c != '~').collect();
            let attr = if !it.enabled {
                dc.color(5)
            } else if i == self.selected && self.vs.is_focused() {
                sel
            } else {
                hot
            };
            let pad = format!(" {label} ");
            if x + str_width(&pad) > w {
                break;
            }
            b.move_str(x, &pad, attr);
            x += str_width(&pad);
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        TOOLBAR_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        if let Event::KeyDown(k) = ev {
            if self.vs.is_focused() {
                match (k.key, k.mods) {
                    (Key::Left, Mods::NONE) => {
                        self.move_sel(-1);
                        ev.clear();
                        return;
                    }
                    (Key::Right, Mods::NONE) => {
                        self.move_sel(1);
                        ev.clear();
                        return;
                    }
                    (Key::Char(' '), Mods::NONE) | (Key::Enter, Mods::NONE) => {
                        self.activate(self.selected, ctx);
                        ev.clear();
                        return;
                    }
                    _ => {}
                }
            }
            for (i, it) in self.items.iter().enumerate() {
                if !it.enabled || it.is_separator() {
                    continue;
                }
                let hot = hotkey(&it.title);
                let by_alt = matches!((k.alt_char(), hot), (Some(a), Some(h)) if same_hotkey(a, h));
                let by_letter = ctx.phase == Phase::PostProcess && k.text_char().map(to_upper) == hot;
                if by_alt || by_letter {
                    self.selected = i;
                    self.activate(i, ctx);
                    ev.clear();
                    return;
                }
            }
        }
        if let Event::MouseDown(m) = ev {
            let local = self.vs.make_local(m.pos);
            if self.vs.extent().contains(local) {
                if let Some(i) = self.item_at(local.x) {
                    self.selected = i;
                    self.activate(i, ctx);
                }
                ev.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::cm;
    use crate::platform::HeadlessBackend;
    use crate::program::Program;

    #[test]
    fn draws_items() {
        let tb = Toolbar::new(Rect::new(0, 0, 30, 1)).with_items(vec![
            ToolbarItem::new("~N~ew", cm::OK),
            ToolbarItem::separator(),
            ToolbarItem::new("~S~ave", cm::NO),
        ]);
        let mut app = Program::new(Box::new(HeadlessBackend::new(50, 10)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(1, 1, 32, 4), "Tools", 0);
        w.add(tb);
        app.insert_window(w);
        app.redraw();
        let t = app.screen_text();
        assert!(t.contains("New") || t.contains("Нов"), "{t}");
    }
}
