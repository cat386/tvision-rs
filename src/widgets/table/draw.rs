//! Отрисовка таблицы.

use crate::color::Attr;
use crate::drawbuf::DrawBuffer;
use crate::text::{fit_width, str_width};
use crate::view::DrawCtx;

use super::column::{zebra_of, Align, SelectionMode, TableColors, DEFAULT_TABLE_COLORS};
use super::grid::Table;

impl Table {
    /// Цвета: свои или по палитре владельца.
    fn palette_colors(&self, dc: &DrawCtx) -> TableColors {
        if let Some(c) = self.colors {
            return c;
        }
        let pick = |n: [u8; 7]| {
            let a: Vec<Attr> = n.iter().map(|&i| dc.color(i)).collect();
            TableColors {
                normal: a[0],
                zebra: zebra_of(a[0]),
                header: a[1],
                header_sorted: a[2],
                cursor: a[3],
                cursor_inactive: a[4],
                selected: a[5],
                grid: a[6],
                row_number: a[6],
            }
        };
        // У таблицы пустая палитра: номера цветов идут прямо к владельцу.
        // [обычный, заголовок, отсортированный, курсор, курсор без фокуса, выделение, сетка]
        match dc.owner_palette_len() {
            // Окно: 6 — текст, 7 — выделенный текст, 2 — активная рамка,
            // 3 — значки рамки, 4–5 — полоса прокрутки, 1 — пассивная рамка.
            8 => pick([6, 2, 3, 7, 4, 5, 1]),
            // Диалог: 26–29 — список, 7–8 — метка.
            32 => pick([26, 7, 8, 27, 28, 28, 29]),
            // Прямо на рабочем столе: номера синего окна в палитре приложения.
            n if n >= 100 => pick([13, 9, 10, 14, 11, 12, 8]),
            _ => DEFAULT_TABLE_COLORS,
        }
    }

    /// Отрисовка таблицы: заголовок, строки, сетка, номера строк, строка
    /// правки.
    pub(super) fn draw_table(&self, dc: &mut DrawCtx) {
        let colors = self.palette_colors(dc);
        let w = self.vs.size.x.max(0) as usize;
        let focused = self.vs.is_focused();
        let vis = self.visible_cols();
        let slots = self.layout();
        let rn_w = self.row_num_width();
        let sep = self.sep();
        let rows = self.model.row_count();
        let mut y = 0;

        // Заголовок.
        if self.show_header {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', colors.header, w);
            for s in &slots {
                let c = vis[s.vis];
                let mut title = self.title_of(c);
                let sorted = self.sort.filter(|(sc, _)| *sc == c);
                if let Some((_, asc)) = sorted {
                    title.push(if asc { '▲' } else { '▼' });
                }
                let attr = if sorted.is_some() { colors.header_sorted } else { colors.header };
                let align = if self.columns.get(c).map(|x| x.align) == Some(Align::Right) { Align::Right } else { Align::Center };
                b.move_str(s.x as usize, &fit_width(&title, s.w as usize, align), attr);
                if sep == 1 && s.x + s.full < w as i32 {
                    b.move_char((s.x + s.full) as usize, '│', colors.header, 1);
                }
            }
            if rn_w > 0 {
                b.move_str(0, &" ".repeat((rn_w - sep) as usize), colors.header);
                if sep == 1 {
                    b.move_char((rn_w - 1) as usize, '│', colors.header, 1);
                }
            }
            dc.write_line(0, y, self.vs.size.x, 1, &b);
            y += 1;
            if self.show_grid {
                let mut b = DrawBuffer::new(w);
                b.move_char(0, '─', colors.grid, w);
                if rn_w > 0 {
                    b.move_char((rn_w - 1) as usize, '┼', colors.grid, 1);
                }
                for s in &slots {
                    if s.x + s.full < w as i32 {
                        b.move_char((s.x + s.full) as usize, '┼', colors.grid, 1);
                    }
                }
                dc.write_line(0, y, self.vs.size.x, 1, &b);
                y += 1;
            }
        }

        // Строки.
        let mut row = self.top_row;
        while y < self.vs.size.y {
            let mut b = DrawBuffer::new(w);
            if row >= rows {
                b.move_char(0, ' ', colors.normal, w);
                if rows == 0 && row == 0 {
                    b.move_str(1, crate::locale::tr(crate::widgets::listbox::EMPTY_TEXT), colors.normal);
                }
                // Продолжить линии сетки до низа.
                if sep == 1 {
                    if rn_w > 0 {
                        b.move_char((rn_w - 1) as usize, '│', colors.grid, 1);
                    }
                    for s in &slots {
                        if s.x + s.full < w as i32 {
                            b.move_char((s.x + s.full) as usize, '│', colors.grid, 1);
                        }
                    }
                }
                dc.write_line(0, y, self.vs.size.x, 1, &b);
                y += 1;
                row += 1;
                continue;
            }
            let base = if self.zebra && row % 2 == 1 { colors.zebra } else { colors.normal };
            let row_sel = self.selected.contains(&row);
            let row_attr = if row_sel { colors.selected } else { base };
            let is_cur_row = row == self.cur_row;
            let cursor_attr = if focused { colors.cursor } else { colors.cursor_inactive };
            let line_attr = if is_cur_row && self.selection_mode == SelectionMode::Row { cursor_attr } else { row_attr };
            b.move_char(0, ' ', line_attr, w);
            let mut continuation: Vec<_> = (1..self.row_height.min(self.vs.size.y - y))
                .map(|_| {
                    let mut line = DrawBuffer::new(w);
                    line.move_char(0, ' ', line_attr, w);
                    if rn_w > 0 && sep == 1 {
                        line.move_char((rn_w - 1) as usize, '│', colors.grid, 1);
                    }
                    line
                })
                .collect();
            if rn_w > 0 {
                let n = (row + self.row_number_base).to_string();
                b.move_str(0, &fit_width(&n, (rn_w - sep) as usize, Align::Right), colors.row_number);
                if sep == 1 {
                    b.move_char((rn_w - 1) as usize, '│', colors.grid, 1);
                }
            }
            for s in &slots {
                let c = vis[s.vis];
                let cell_cur = is_cur_row && self.selection_mode == SelectionMode::Cell && s.vis == self.cur_vis;
                let attr = if cell_cur { cursor_attr } else { line_attr };
                let editing = self.edit.as_ref().filter(|e| e.row == row && e.col == c);
                let text = match editing {
                    Some(e) if e.widget.is_some() => String::new(),
                    Some(e) => {
                        // Текст правки: прокручиваем так, чтобы курсор был виден.
                        let start = e.pos.saturating_sub(s.w.max(1) as usize - 1);
                        e.text[start..].iter().collect::<String>()
                    }
                    None => match self.cell_editor(c) {
                        Some((super::CellEditor::CheckBox, super::CellDisplay::Always)) => self
                            .model
                            .checked(row, c)
                            .map_or_else(|| self.model.cell(row, c), |checked| if checked { "[x]" } else { "[ ]" }.to_owned()),
                        Some((super::CellEditor::InputLine { .. }, super::CellDisplay::Always)) if s.w >= 2 => {
                            format!("[{}]", fit_width(&self.model.cell(row, c), (s.w - 2) as usize, Align::Left))
                        }
                        _ => self.model.cell(row, c),
                    },
                };
                let align = if editing.is_some() { Align::Left } else { self.columns.get(c).map(|x| x.align).unwrap_or_default() };
                let mut lines = text.split('\n');
                let first = lines.next().unwrap_or_default().trim_end_matches('\r');
                let shown = if editing.is_some() {
                    // Без «…»: при правке видна часть текста у курсора.
                    let t = crate::text::truncate_width(first, s.w as usize);
                    let pad = s.w as usize - str_width(t);
                    format!("{}{}", t, " ".repeat(pad))
                } else {
                    fit_width(first, s.w as usize, align)
                };
                b.move_str(s.x as usize, &shown, if editing.is_some() { colors.cursor } else { attr });
                for line in &mut continuation {
                    let text = lines.next().unwrap_or_default().trim_end_matches('\r');
                    line.move_str(s.x as usize, &fit_width(text, s.w as usize, align), attr);
                }
                if sep == 1 && s.x + s.full < w as i32 {
                    let border = if line_attr == base { colors.grid } else { line_attr };
                    b.move_char((s.x + s.full) as usize, '│', border, 1);
                    for line in &mut continuation {
                        line.move_char((s.x + s.full) as usize, '│', border, 1);
                    }
                }
            }
            dc.write_line(0, y, self.vs.size.x, 1, &b);
            y += 1;
            for line in continuation {
                dc.write_line(0, y, self.vs.size.x, 1, &line);
                y += 1;
            }
            row += 1;
        }
        if let Some(edit) = &self.edit {
            if let (Some(widget), Some(bounds)) = (&edit.widget, self.cell_bounds(edit.row, edit.col)) {
                widget.draw(&mut dc.sub(bounds, widget.palette()));
            }
        }
    }
}
