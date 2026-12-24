//! Всплывающие редакторы, открываемые из текущей ячейки.

use crate::event::cm;
use crate::geometry::{Point, Rect};
use crate::view::{of, Ctx, View};
use crate::widgets::{fd, CalendarPopup, Color256Dialog, ColorSel, ComboWindow, Date, DateFormat, FileDialog, ToastLevel};

use super::Table;

const POPUP_TAG: u16 = 1;

/// Редактор текстового значения ячейки, открываемый по F2 или двойному щелчку.
pub enum PopupEditor {
    /// Записывает дату в формате ISO 8601.
    Date,
    /// Записывает номер цвета xterm от 0 до 255.
    Color,
    /// Записывает выбранный пункт.
    List(Vec<String>),
    /// Записывает путь из файлового диалога.
    Path { wildcard: String },
}

impl PopupEditor {
    fn create(&self, value: &str) -> Option<Box<dyn View>> {
        use crate::view::Value;
        Some(match self {
            Self::Date => Box::new(CalendarPopup::new(Point::default(), Date::parse(value).unwrap_or_else(Date::today), None, None)),
            Self::Color => {
                let mut dialog = Color256Dialog::new(ColorSel::Foreground, 7);
                dialog.set_data(&Value::U32(u32::from(value.parse::<u8>().unwrap_or(7))));
                Box::new(dialog)
            }
            Self::List(items) => {
                if items.is_empty() {
                    return None;
                }
                let focus = items.iter().position(|item| item == value).unwrap_or(0);
                let width = items.iter().map(|item| crate::text::str_width(item)).max().unwrap_or(0).clamp(8, 36) as i32 + 3;
                let height = items.len().min(8) as i32 + 2;
                Box::new(ComboWindow::new(Rect::new(0, 0, width, height), items.clone(), focus))
            }
            Self::Path { wildcard } => {
                let mut dialog = FileDialog::new(wildcard, "Выбрать файл", "Путь", fd::OPEN_BUTTON, 0);
                if !value.is_empty() {
                    dialog.set_data(&Value::Str(value.to_owned()));
                }
                Box::new(dialog)
            }
        })
    }

    fn result(command: u16, view: &dyn View) -> Option<String> {
        let view = view.as_any();
        if command == cm::FILE_OPEN {
            return Some(view.downcast_ref::<FileDialog>()?.file_name().to_str()?.to_owned());
        }
        if command != cm::OK {
            return None;
        }
        if let Some(calendar) = view.downcast_ref::<CalendarPopup>() {
            Some(calendar.date().format(DateFormat::Iso))
        } else if let Some(color) = view.downcast_ref::<Color256Dialog>() {
            Some(color.color().to_string())
        } else {
            view.downcast_ref::<ComboWindow>()?.selection()
        }
    }
}

/// Координаты ячейки и окна в рабочем столе. Окно предпочитает свободное
/// место снизу, затем сверху. Если не помещается ни там, ни там, прижимается к краю.
fn placement(cell: Rect, size: Point, desktop: Point) -> Option<Rect> {
    if size.x > desktop.x || size.y > desktop.y {
        return None;
    }
    let x = cell.a.x.clamp(0, desktop.x - size.x);
    let y = if cell.b.y + size.y <= desktop.y { cell.b.y } else { cell.a.y - size.y };
    Some(Rect::from_origin_size(Point::new(x, y.clamp(0, desktop.y - size.y)), size))
}

impl Table {
    /// Настраивает всплывающий редактор для столбца модели.
    /// Значение загружается через cell и записывается через set_cell.
    pub fn with_popup_editor(mut self, col: usize, editor: PopupEditor) -> Self {
        self.cancel_cell_edit();
        self.editor_factories.remove(&col);
        self.popup_editors.insert(col, editor);
        self
    }

    pub(super) fn activate_cell_editor(&mut self, ctx: &mut Ctx) {
        let (row, col) = self.cursor();
        self.track_cursor();
        let Some(editor) = self.popup_editors.get(&col) else {
            self.start_edit(None);
            return;
        };
        if self.pending_popup.is_some() {
            return;
        }
        let Some(cell) = self.cell_bounds(row, col) else { return };
        let Some(mut view) = editor.create(&self.model.cell(row, col)) else { return };
        let table_id = self.vs.id;
        self.pending_popup = Some((row, col, self.model.revision()));
        ctx.with_program(move |app| {
            let Some((table, _)) = app.group.geometry_of(table_id) else { return };
            let Some(owner) = app.group.owner_origin_of(table_id) else { return };
            let desktop = &app.desktop().group.vs;
            let origin = owner + table.a - desktop.origin;
            let cell = cell.moved(origin.x, origin.y);
            if let Some(bounds) = placement(cell, view.vs().size, desktop.size) {
                view.vs_mut().options &= !of::CENTERED;
                view.change_bounds(bounds);
                app.ctx.exec(view, Some(table_id), POPUP_TAG);
            } else {
                if let Some(table) = app.find_mut::<Table>(table_id) {
                    table.pending_popup = None;
                }
                app.ctx.notify(ToastLevel::Warning, "Редактор ячейки", "Недостаточно места для открытия редактора");
            }
        });
    }

    pub(super) fn popup_result(&mut self, tag: u16, command: u16, view: &dyn View, ctx: &mut Ctx) {
        if tag != POPUP_TAG {
            return;
        }
        let Some((row, col, revision)) = self.pending_popup.take() else { return };
        if revision != self.model.revision() {
            self.refresh();
            return;
        }
        let Some(value) = PopupEditor::result(command, view) else { return };
        if !self.allow_edit || row >= self.model.row_count() || col >= self.model.col_count() || !self.model.editable(row, col) {
            return;
        }
        if self.model.set_cell(row, col, &value) {
            self.refresh();
            ctx.message(cm::TABLE_CELL_EDITED, crate::event::Info::Id(self.vs.id));
        } else {
            ctx.notify(ToastLevel::Warning, "Редактор ячейки", "Модель отклонила значение");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_below_or_above_and_clamps_to_the_desktop() {
        let size = Point::new(23, 10);
        let desktop = Point::new(80, 23);
        assert_eq!(placement(Rect::new(4, 2, 12, 3), size, desktop), Some(Rect::new(4, 3, 27, 13)));
        assert_eq!(placement(Rect::new(74, 21, 80, 22), size, desktop), Some(Rect::new(57, 11, 80, 21)));
        assert_eq!(placement(Rect::new(-2, 21, 5, 22), size, desktop), Some(Rect::new(0, 11, 23, 21)));
        assert_eq!(placement(Rect::new(0, 0, 1, 1), size, Point::new(20, 9)), None);
    }
}
