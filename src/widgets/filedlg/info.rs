//! `TFileInfoPane`: строка сведений о выбранном файле.

use super::*;

/// Сведения о выбранном файле внизу диалога (`TFileInfoPane`).
pub struct FileInfoPane {
    pub vs: ViewState,
    /// Каталог + шаблон (первая строка).
    pub path: String,
    pub entry: Option<FileEntry>,
}

pub(super) const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl FileInfoPane {
    pub fn new(bounds: Rect) -> Self {
        FileInfoPane { vs: ViewState::new(bounds), path: String::new(), entry: None }
    }
}

impl View for FileInfoPane {
    crate::impl_view_basics!();

    /// Порт `TFileInfoPane::draw`.
    fn draw(&self, dc: &mut DrawCtx) {
        let color = dc.color(1);
        let w = self.vs.size.x.max(0) as usize;
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', color, w);
        b.move_str(1, &self.path, color);
        dc.write_line(0, 0, self.vs.size.x, 1, &b);

        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', color, w);
        if let Some(e) = &self.entry {
            b.move_str(1, &e.display(), color);
            if w > 38 && e.name != ".." {
                if !e.is_dir {
                    b.move_str(w - 38, &e.size.to_string(), color);
                }
                if let Some(t) = e.modified {
                    let (y, mo, d, h, mi) = civil_time(t);
                    let (h12, pm) = (if h % 12 == 0 { 12 } else { h % 12 }, h >= 12);
                    let s = if crate::locale::language() == crate::locale::Language::Ru {
                        // По-русски: день.месяц.год часы:минуты.
                        format!("{:02}.{:02}.{} {:2}:{:02}", d, mo, y, h, mi)
                    } else {
                        format!("{} {:02}, {} {:2}:{:02}{}", MONTHS[(mo - 1) as usize], d, y, h12, mi, if pm { "pm" } else { "am" })
                    };
                    b.move_str(w - 22, &s, color);
                }
            }
        }
        dc.write_line(0, 1, self.vs.size.x, 1, &b);
        if self.vs.size.y > 2 {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', color, w);
            dc.write_line(0, 2, self.vs.size.x, self.vs.size.y - 2, &b);
        }
    }

    fn palette(&self) -> &'static [u8] {
        crate::color::palettes::INFO_PANE
    }
}
