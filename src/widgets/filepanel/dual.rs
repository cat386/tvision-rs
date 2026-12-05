//! Две панели рядом: `DualPanel`.

use std::path::Path;

use crate::event::{Event, Key, Mods};
use crate::geometry::Rect;
use crate::group::Group;
use crate::view::{gf, of, sf, Ctx, DrawCtx, View, ViewId, ViewState};

use super::panel::FilePanel;

/// Две файловые панели рядом (как в lfm, MC и DN): Tab переключает
/// панели, режим одной панели, обмен местами, «тот же каталог».
///
/// Панели — дети группы; к ним можно обращаться через [`DualPanel::active`]
/// и [`DualPanel::other`] (или `app.find_mut::<FilePanel>(id)`).
pub struct DualPanel {
    pub group: Group,
    left: ViewId,
    right: ViewId,
    /// Показана только активная панель.
    pub single: bool,
}

impl DualPanel {
    pub fn new(bounds: Rect, left_path: &Path, right_path: &Path) -> Self {
        let mut group = Group::new(bounds);
        group.vs.options |= of::SELECTABLE;
        group.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        let ext = group.vs.extent();
        let left = group.add(FilePanel::new(ext, left_path));
        let right = group.add(FilePanel::new(ext, right_path));
        let mut d = DualPanel { group, left, right, single: false };
        d.layout();
        d
    }

    pub fn left_id(&self) -> ViewId {
        self.left
    }

    pub fn right_id(&self) -> ViewId {
        self.right
    }

    /// Id панели в фокусе.
    pub fn active_id(&self) -> ViewId {
        self.group.current_view().map(|v| v.vs().id).unwrap_or(self.left)
    }

    /// Id другой панели.
    pub fn other_id(&self) -> ViewId {
        if self.active_id() == self.left {
            self.right
        } else {
            self.left
        }
    }

    pub fn active(&self) -> &FilePanel {
        self.group.find::<FilePanel>(self.active_id()).expect("панель")
    }

    pub fn active_mut(&mut self) -> &mut FilePanel {
        let id = self.active_id();
        self.group.find_mut::<FilePanel>(id).expect("панель")
    }

    pub fn other(&self) -> &FilePanel {
        self.group.find::<FilePanel>(self.other_id()).expect("панель")
    }

    pub fn other_mut(&mut self) -> &mut FilePanel {
        let id = self.other_id();
        self.group.find_mut::<FilePanel>(id).expect("панель")
    }

    /// Обе панели: (левая, правая).
    pub fn panel_mut(&mut self, id: ViewId) -> Option<&mut FilePanel> {
        self.group.find_mut::<FilePanel>(id)
    }

    /// Одна или две панели.
    pub fn toggle_single(&mut self) {
        self.single = !self.single;
        self.layout();
    }

    /// Поменять панели местами (каталоги остаются за панелями).
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.left, &mut self.right);
        self.layout();
    }

    /// Открыть в другой панели каталог активной (`=` в lfm).
    pub fn sync_other(&mut self) {
        let path = self.active().path().to_path_buf();
        let _ = self.other_mut().set_path(&path);
    }

    /// Разместить панели по ширине группы.
    pub fn layout(&mut self) {
        let ext = self.group.vs.extent();
        let half = ext.b.x / 2;
        let active = self.active_id();
        let (lr, rr) = (Rect::new(0, 0, half, ext.b.y), Rect::new(half, 0, ext.b.x, ext.b.y));
        for (id, r) in [(self.left, lr), (self.right, rr)] {
            let single = self.single;
            if let Some(p) = self.group.find_mut::<FilePanel>(id) {
                p.change_bounds(if single { ext } else { r });
                p.set_state(sf::VISIBLE, !single || id == active);
            }
        }
    }

    /// Переключить фокус на другую панель (в режиме одной — показать её).
    pub fn switch(&mut self, ctx: &mut Ctx) {
        let other = self.other_id();
        self.group.select_id(other, ctx);
        if self.single {
            self.layout();
        }
    }
}

impl View for DualPanel {
    fn vs(&self) -> &ViewState {
        &self.group.vs
    }
    fn vs_mut(&mut self) -> &mut ViewState {
        &mut self.group.vs
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any> {
        self
    }
    fn as_group(&self) -> Option<&Group> {
        Some(&self.group)
    }
    fn as_group_mut(&mut self) -> Option<&mut Group> {
        Some(&mut self.group)
    }
    fn help_ctx(&self) -> u16 {
        self.group.help_ctx()
    }

    fn draw(&self, dc: &mut DrawCtx) {
        self.group.draw_children(dc);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        self.group.handle_group_event(ev, ctx);
        if let Event::KeyDown(k) = ev {
            if k.key == Key::Tab && k.mods == Mods::NONE && self.group.vs.is_focused() {
                self.switch(ctx);
                ev.clear();
            }
        }
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        self.group.set_group_state(flag, enable);
    }

    fn change_bounds(&mut self, bounds: Rect) {
        self.group.vs.set_bounds(bounds);
        self.layout();
    }
}
