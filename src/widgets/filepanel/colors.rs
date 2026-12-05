//! Цвета панели `FilePanelColors`.

use crate::color::{self, attr, attr256, is_bg256, with_fg256, with_fore, xterm_rgb, Attr};

use super::entry::{FileClass, FILE_CLASSES};

/// Цвета панели (готовые атрибуты).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilePanelColors {
    pub frame: Attr,
    pub frame_active: Attr,
    /// Заголовок (путь, вкладка) в рамке неактивной/активной панели.
    pub title: Attr,
    pub title_active: Attr,
    /// Заголовки столбцов.
    pub header: Attr,
    /// Курсор.
    pub cursor: Attr,
    /// Выделенный файл.
    pub marked: Attr,
    /// Курсор на выделенном файле.
    pub marked_cursor: Attr,
    /// Строка сведений внизу.
    pub info: Attr,
    /// Цвета классов файлов ([`FileClass`] как индекс).
    pub classes: [Attr; FILE_CLASSES],
}

impl FilePanelColors {
    /// Цвета из четырёх базовых: рамка (неактивная/активная), обычный текст,
    /// курсор. Для 256-цветного фона типы файлов раскрашиваются цветами
    /// gruvbox, для 16-цветного — цветами BIOS (как в MC и DN).
    pub fn derive(frame: Attr, frame_active: Attr, normal: Attr, cursor: Attr) -> FilePanelColors {
        if is_bg256(normal) {
            let bg = xterm_rgb(color::bg256(normal));
            let light = ((bg >> 16) & 0xFF) + ((bg >> 8) & 0xFF) + (bg & 0xFF) > 3 * 150;
            // Классы: обычный, каталог, программа, ссылка, архив, изображение,
            // звук, видео, документ, исходник, данные, временный.
            let fg: [u8; FILE_CLASSES] = if light {
                [237, 24, 100, 66, 96, 130, 132, 88, 239, 30, 136, 245]
            } else {
                [223, 109, 142, 108, 175, 208, 132, 166, 250, 72, 172, 243]
            };
            let classes = fg.map(|f| with_fg256(normal, f));
            let yellow = if light { 136 } else { 214 };
            FilePanelColors {
                frame,
                frame_active,
                title: frame,
                title_active: with_fg256(frame_active, yellow),
                header: with_fg256(normal, yellow),
                cursor,
                marked: with_fg256(normal, yellow),
                marked_cursor: attr256(if light { 230 } else { 235 }, yellow),
                info: normal,
                classes,
            }
        } else {
            let dark = matches!(color::back(normal), 0 | 1 | 4 | 5 | 8);
            let classes = if dark {
                [7u8, 15, 10, 11, 13, 12, 12, 12, 3, 2, 6, 8].map(|f| with_fore(normal, f))
            } else {
                let mut c = [normal; FILE_CLASSES];
                c[FileClass::Dir as usize] = with_fore(normal, 15);
                c[FileClass::Exec as usize] = with_fore(normal, 2);
                c[FileClass::Archive as usize] = with_fore(normal, 5);
                c
            };
            let (cur, mcur) = if dark { (attr(0, 3), attr(14, 3)) } else { (cursor, with_fore(cursor, 14)) };
            FilePanelColors {
                frame,
                frame_active,
                title: frame,
                title_active: if dark { attr(0, 3) } else { frame_active },
                header: with_fore(normal, 14),
                cursor: cur,
                marked: with_fore(normal, 14),
                marked_cursor: mcur,
                info: normal,
                classes,
            }
        }
    }
}
