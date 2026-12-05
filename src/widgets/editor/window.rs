//! Окно редактора: индикатор строки и столбца `Indicator` и
//! `EditWindow`.

use std::path::Path;

use crate::color::palettes;
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info};
use crate::geometry::{Point, Rect};
use crate::view::{gf, of, sf, Ctx, DrawCtx, View, ViewId, ViewState};
use crate::widgets::scrollbar::ScrollBar;
use crate::widgets::window::Window;

use super::file::FileEditor;

/// Индикатор строки:столбца в нижней рамке окна редактора (`TIndicator`).
pub struct Indicator {
    pub vs: ViewState,
    pub location: Point,
    pub modified: bool,
}

impl Indicator {
    pub fn new(bounds: Rect) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.grow_mode = gf::GROW_LO_Y | gf::GROW_HI_Y;
        Indicator { vs, location: Point::default(), modified: false }
    }
}

impl View for Indicator {
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let (color, frame) = if self.vs.state & sf::DRAGGING == 0 { (dc.color(1), '═') } else { (dc.color(2), '─') };
        let w = self.vs.size.x.max(0) as usize;
        let mut b = DrawBuffer::new(w);
        b.move_char(0, frame, color, w);
        if self.modified {
            b.put_char(0, '☼');
        }
        let s = format!(" {}:{} ", self.location.y + 1, self.location.x + 1);
        let colon = s.find(':').unwrap_or(0);
        b.move_str(8usize.saturating_sub(colon), &s, color);
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        palettes::INDICATOR
    }

    fn handle_event(&mut self, ev: &mut Event, _ctx: &mut Ctx) {
        if let Event::Broadcast(m) = ev {
            if let (cm::INDICATOR_SET, Info::Indicator { id, line, col, modified }) = (m.command, &m.info) {
                if *id == self.vs.id {
                    self.location = Point::new(*col as i32, *line as i32);
                    self.modified = *modified;
                }
            }
        }
    }
}

/// Окно редактора файла (`TEditWindow`): рамка, полосы прокрутки, индикатор.
pub struct EditWindow {
    pub win: Window,
    pub editor_id: ViewId,
}

impl EditWindow {
    /// Пустое `file_name` — новый безымянный файл.
    pub fn new(bounds: Rect, file_name: &Path, number: i16) -> Self {
        let mut win = Window::new(bounds, "", number);
        win.group.vs.options |= of::TILEABLE;
        let size = win.group.vs.size;
        let mut hsb = ScrollBar::new(Rect::new(18, size.y - 1, size.x - 2, size.y));
        hsb.vs.state &= !sf::VISIBLE;
        let hsb = win.add(hsb);
        let vsb = win.standard_scroll_bar(true);
        let ind = win.add(Indicator::new(Rect::new(2, size.y - 1, 16, size.y)));
        let fe = FileEditor::new(win.interior(), Some(hsb), Some(vsb), Some(ind), file_name);
        let editor_id = win.add(fe);
        let mut w = EditWindow { win, editor_id };
        w.show_h_scroll(true);
        w
    }

    fn show_h_scroll(&mut self, show: bool) {
        // Горизонтальная полоса видна только у активного окна (как в оригинале).
        let ids: Vec<ViewId> = self.win.group.children.iter().filter(|c| c.as_any().is::<ScrollBar>()).map(|c| c.vs().id).collect();
        for id in ids {
            if let Some(sb) = self.win.group.find_mut::<ScrollBar>(id) {
                if sb.vs.size.y == 1 {
                    if show {
                        sb.vs.state |= sf::VISIBLE;
                    } else {
                        sb.vs.state &= !sf::VISIBLE;
                    }
                }
            }
        }
    }

    pub fn editor(&self) -> &FileEditor {
        self.win.group.find::<FileEditor>(self.editor_id).unwrap()
    }

    pub fn editor_mut(&mut self) -> &mut FileEditor {
        let id = self.editor_id;
        self.win.group.find_mut::<FileEditor>(id).unwrap()
    }
}

impl View for EditWindow {
    crate::impl_group_basics!(win.group);

    fn as_window(&self) -> Option<&Window> {
        Some(&self.win)
    }

    fn as_window_mut(&mut self) -> Option<&mut Window> {
        Some(&mut self.win)
    }

    fn draw(&self, dc: &mut DrawCtx) {
        // Заголовок (имя файла) обновляется в `handle_event`.
        self.win.draw_window(dc);
    }

    fn palette(&self) -> &'static [u8] {
        self.win.palette
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        self.win.set_window_state(flag, enable);
        if flag & sf::ACTIVE != 0 || flag & sf::SELECTED != 0 {
            let active = self.win.group.vs.is_active();
            self.show_h_scroll(active);
        }
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.win.handle_window_event(ev, ctx);
        let t = self.editor().title();
        if self.win.title != t {
            self.win.title = t;
        }
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        self.win.group.valid(command, ctx)
    }

    fn size_limits(&self, owner_size: Point) -> (Point, Point) {
        (crate::widgets::window::MIN_WIN_SIZE, owner_size)
    }
}
