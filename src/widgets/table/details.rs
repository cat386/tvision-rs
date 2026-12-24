//! Панель подробностей для текущей записи.

use crate::geometry::Rect;
use crate::view::{Ctx, View};
use crate::widgets::ToastLevel;

use super::{Table, TableModel};

pub(super) type DetailsFactory = dyn Fn(&dyn TableModel, usize, usize, Rect) -> Box<dyn View>;

impl Table {
    /// Подключить панель подробностей, открываемую клавишей F4.
    ///
    /// Фабрика получает модель, строку, столбец и доступные границы на
    /// рабочем столе. Она вызывается только при открытии панели. Панель
    /// должна поддерживать модальный выход, например через `Dialog`.
    pub fn with_details_panel(mut self, factory: impl Fn(&dyn TableModel, usize, usize, Rect) -> Box<dyn View> + 'static) -> Self {
        self.details_panel = Some(Box::new(factory));
        self
    }

    pub(super) fn open_details(&mut self, ctx: &mut Ctx) {
        if self.model.row_count() == 0 || !self.finish_edit(true, ctx) {
            return;
        }
        let id = self.vs.id;
        ctx.with_program(move |app| {
            let size = app.desktop().group.vs.size;
            if size.x < 4 || size.y < 4 {
                app.ctx.notify(ToastLevel::Warning, "Подробности", "Недостаточно места для открытия панели");
                return;
            }
            let Some(table) = app.find::<Table>(id) else { return };
            let Some(factory) = &table.details_panel else { return };
            let (row, col) = table.cursor();
            if row < table.model.row_count() {
                let panel = factory(table.model(), row, col, Rect::new(1, 1, size.x - 1, size.y - 1));
                app.ctx.exec(panel, None, 0);
            }
        });
    }
}
