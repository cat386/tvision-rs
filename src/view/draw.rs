//! Контекст отрисовки (`DrawCtx`): вывод в буфер, палитры, отсечение.

use super::*;

/// Номера цветов палитры диалога → номера цветов окна (для элементов
/// диалога, которые лежат прямо в окне, см. [`DrawCtx::map_color`]).
///
/// Цвета окна: 1 — пассивная рамка, 2 — активная рамка, 3 — значки рамки,
/// 4 — полоса прокрутки, 5 — её кнопки, 6 — текст, 7 — выделенный текст,
/// 8 — резерв.
pub const DIALOG_IN_WINDOW: [u8; 32] = [
    1, 2, 3, 4, 5, 6, // рамка, полоса прокрутки, текст
    6, 7, 3, // подпись: обычная, выбранная, горячая буква
    7, 7, 7, 1, 3,
    1, // кнопка: обычная, по умолчанию, выбранная, запрещённая, горячая буква, тень
    6, 7, 3, // флажки: обычные, выбранный, горячая буква
    7, 6, 3, // строка ввода: обычная, выделение, стрелки
    3, 1, // история: стрелка, края
    4, 5, // окно истории: полоса прокрутки
    6, 7, 7, 1, // список: обычный, курсор, выбранный, разделитель
    6, 1, 8, // информация, запрещённые флажки, резерв
];

/// Контекст отрисовки: «окно» в экранный буфер для одного представления.
///
/// Все координаты в методах — локальные координаты представления.
/// Вывод автоматически обрезается по видимой области (своей и всех владельцев).
pub struct DrawCtx<'a> {
    screen: &'a mut ScreenBuffer,
    /// Абсолютная позиция левого верхнего угла представления.
    origin: Point,
    /// Абсолютная область, в которую можно рисовать.
    clip: Rect,
    /// Палитра приложения: номер цвета → атрибут (в том числе 256-цветный).
    app_palette: &'a [Attr],
    /// Цепочка палитр представлений от самого внешнего (первая) до текущего
    /// (последняя): номер цвета → номер цвета владельца.
    palettes: Vec<&'a [u8]>,
    /// Разрешённые команды (нужны, например, строке состояния и кнопкам).
    pub commands: &'a CommandSet,
    /// Размер текущего представления.
    pub size: Point,
}

impl<'a> DrawCtx<'a> {
    /// Корневой контекст на весь экран.
    pub fn new(screen: &'a mut ScreenBuffer, app_palette: &'a [Attr], commands: &'a CommandSet) -> Self {
        let size = Point::new(screen.width as i32, screen.height as i32);
        DrawCtx {
            screen,
            origin: Point::default(),
            clip: Rect::from_origin_size(Point::default(), size),
            app_palette,
            palettes: Vec::new(),
            commands,
            size,
        }
    }

    /// Контекст для дочернего представления с границами `bounds`
    /// (в локальных координатах текущего) и палитрой `palette`.
    pub fn sub(&mut self, bounds: Rect, palette: &'static [u8]) -> DrawCtx<'_> {
        let abs = bounds.moved(self.origin.x, self.origin.y);
        let mut palettes = self.palettes.clone();
        palettes.push(palette);
        DrawCtx {
            screen: self.screen,
            origin: abs.a,
            clip: self.clip.intersect(&abs),
            app_palette: self.app_palette,
            palettes,
            commands: self.commands,
            size: bounds.size(),
        }
    }

    /// Как [`sub`](Self::sub), но цепочка палитр начинается заново —
    /// как у представления, лежащего прямо на рабочем столе. Нужно, чтобы
    /// нарисовать «чужое» окно или диалог внутри своего представления
    /// (например, форму в дизайнере) с его настоящими цветами.
    pub fn sub_root(&mut self, bounds: Rect, palette: &'static [u8]) -> DrawCtx<'_> {
        let abs = bounds.moved(self.origin.x, self.origin.y);
        DrawCtx {
            screen: self.screen,
            origin: abs.a,
            clip: self.clip.intersect(&abs),
            app_palette: self.app_palette,
            palettes: vec![palette],
            commands: self.commands,
            size: bounds.size(),
        }
    }

    /// Как [`sub_root`](Self::sub_root), но и с другой палитрой
    /// приложения: так редактор тем показывает окна в редактируемых цветах,
    /// не меняя цвета самой программы.
    pub fn sub_themed<'b>(&'b mut self, bounds: Rect, palette: &'static [u8], app_palette: &'b [Attr]) -> DrawCtx<'b> {
        let abs = bounds.moved(self.origin.x, self.origin.y);
        DrawCtx {
            screen: self.screen,
            origin: abs.a,
            clip: self.clip.intersect(&abs),
            app_palette,
            palettes: vec![palette],
            commands: self.commands,
            size: bounds.size(),
        }
    }

    /// Абсолютная позиция представления на экране.
    pub fn origin(&self) -> Point {
        self.origin
    }

    /// Длина ближайшей непустой палитры в цепочке (своей или владельца).
    /// Представление с пустой палитрой может по ней понять, где оно
    /// находится: 8 — в окне, 32 — в диалоге, 135 — прямо на рабочем столе
    /// (палитра приложения). Так устроена таблица [`crate::Table`].
    pub fn owner_palette_len(&self) -> usize {
        self.palettes.iter().rev().find(|p| !p.is_empty()).map(|p| p.len()).unwrap_or(self.app_palette.len())
    }

    /// Перевод номера цвета через цепочку палитр (`mapColor`).
    ///
    /// Номер `color` ищется в палитре представления, полученный номер — в
    /// палитре владельца и т.д. до палитры приложения, которая даёт атрибут.
    /// Пустая палитра пропускает номер без изменений (как у групп без палитры).
    ///
    /// Элементы диалога (список, подпись, кнопка, флажки, строка ввода…)
    /// дают номера из палитры диалога (1–32). Если такой элемент лежит
    /// прямо в обычном окне (палитра из 8 цветов), в оригинале получался
    /// цвет ошибки (белый на красном); здесь номер переводится в
    /// подходящий цвет окна ([`DIALOG_IN_WINDOW`]): текст — текстом окна,
    /// курсор списка и кнопки — выделенным текстом, горячие буквы — цветом
    /// значков рамки.
    pub fn map_color(&self, color: u8) -> Attr {
        if color == 0 {
            return ERROR_ATTR;
        }
        let mut c = color;
        let mut own = true;
        for pal in self.palettes.iter().rev() {
            if pal.is_empty() {
                continue;
            }
            let mut i = c as usize;
            if !own && pal.len() == 8 && (9..=DIALOG_IN_WINDOW.len()).contains(&i) {
                i = DIALOG_IN_WINDOW[i - 1] as usize;
            }
            own = false;
            if i == 0 || i > pal.len() {
                return ERROR_ATTR;
            }
            c = pal[i - 1];
            if c == 0 {
                return ERROR_ATTR;
            }
        }
        // Последнее звено — палитра приложения: номер → атрибут.
        if self.app_palette.is_empty() {
            return c as Attr;
        }
        match self.app_palette.get(c as usize - 1) {
            Some(&a) if a != 0 => a,
            _ => ERROR_ATTR,
        }
    }

    /// Пара цветов (`getColor`): `pair` — два номера цвета (младший байт —
    /// обычный цвет, старший — цвет подсветки; 0 — как обычный). Результат
    /// — пара атрибутов для `move_cstr` (см. [`crate::color::pair`]).
    pub fn get_color(&self, pair: u16) -> AttrPair {
        let lo = self.map_color((pair & 0xFF) as u8);
        let hi_idx = (pair >> 8) as u8;
        let hi = if hi_idx == 0 { lo } else { self.map_color(hi_idx) };
        crate::color::pair(lo, hi)
    }

    /// Атрибут по номеру цвета (младший байт `get_color`).
    pub fn color(&self, idx: u8) -> Attr {
        self.map_color(idx)
    }

    /// Пишет одну ячейку по абсолютным координатам с учётом обрезки
    /// и широких символов.
    /// Уже нарисованная клетка (локальные координаты); `None` — вне
    /// области рисования. Нужна, например, линиям, чтобы соединиться с
    /// рамкой окна ([`crate::widgets::line`]).
    pub fn cell_at(&self, x: i32, y: i32) -> Option<Cell> {
        let p = Point::new(self.origin.x + x, self.origin.y + y);
        if !self.clip.contains(p) {
            return None;
        }
        Some(self.screen.get(p.x as usize, p.y as usize))
    }

    fn put_abs(&mut self, x: i32, y: i32, cell: Cell) {
        if !self.clip.contains(Point::new(x, y)) {
            return;
        }
        let w = self.screen.width;
        let (ux, uy) = (x as usize, y as usize);
        // Не оставляем «половинок» широких символов на экране.
        let old = self.screen.get(ux, uy);
        if old.is_wide_tail() && ux > 0 && !cell.is_wide_tail() {
            let head = self.screen.get_mut(ux - 1, uy);
            if !head.is_wide_tail() && head.width() == 2 {
                head.ch = ' ';
                head.grapheme = None;
            }
        } else if old.width() == 2 && ux + 1 < w && !cell.is_wide_tail() {
            let tail = self.screen.get_mut(ux + 1, uy);
            if tail.is_wide_tail() {
                tail.ch = ' ';
            }
        }
        let mut c = cell;
        // Широкий символ, вторая половина которого обрезана, заменяем пробелом.
        if c.width() == 2 && !self.clip.contains(Point::new(x + 1, y)) {
            c.ch = ' ';
            c.grapheme = None;
        }
        // «Хвост», голова которого обрезана, — тоже пробел.
        if c.is_wide_tail() && !self.clip.contains(Point::new(x - 1, y)) {
            c.ch = ' ';
        }
        *self.screen.get_mut(ux, uy) = c;
    }

    /// Выводит `count` ячеек буфера, начиная с (x, y), в `h` строк подряд
    /// (аналог `writeLine(x, y, w, h, buf)`).
    pub fn write_line(&mut self, x: i32, y: i32, w: i32, h: i32, buf: &DrawBuffer) {
        for dy in 0..h {
            for dx in 0..w.min(buf.len() as i32) {
                let cell = buf.cells[dx as usize].clone();
                self.put_abs(self.origin.x + x + dx, self.origin.y + y + dy, cell);
            }
        }
    }

    /// Перекрашивает уже нарисованные ячейки прямоугольника `r` (локальные
    /// координаты) в атрибут `attr`, не трогая символы. Нужно, например,
    /// чтобы подсветить выделенный элемент в редакторе диалогов.
    pub fn recolor(&mut self, r: Rect, attr: Attr) {
        let abs = r.moved(self.origin.x, self.origin.y).intersect(&self.clip);
        for y in abs.a.y..abs.b.y {
            for x in abs.a.x..abs.b.x {
                self.screen.get_mut(x as usize, y as usize).attr = attr;
            }
        }
    }

    /// Выводит ячейки (аналог `writeBuf` для одной строки).
    pub fn write_cells(&mut self, x: i32, y: i32, cells: &[Cell]) {
        for (dx, c) in cells.iter().enumerate() {
            self.put_abs(self.origin.x + x + dx as i32, self.origin.y + y, c.clone());
        }
    }

    /// Повторяет символ `count` раз (аналог `writeChar`).
    pub fn write_char(&mut self, x: i32, y: i32, ch: char, attr: Attr, count: i32) {
        for dx in 0..count {
            self.put_abs(self.origin.x + x + dx, self.origin.y + y, Cell::new(ch, attr));
        }
    }

    /// Выводит строку (аналог `writeStr`). Возвращает ширину.
    pub fn write_str(&mut self, x: i32, y: i32, s: &str, attr: Attr) -> i32 {
        let mut cx = x;
        for cluster in crate::text::graphemes(s) {
            let w = crate::text::grapheme_width(cluster) as i32;
            if w == 0 {
                continue;
            }
            self.put_abs(self.origin.x + cx, self.origin.y + y, Cell::from_grapheme(cluster, attr));
            if w == 2 {
                self.put_abs(self.origin.x + cx + 1, self.origin.y + y, Cell::new('\0', attr));
            }
            cx += w;
        }
        cx - x
    }

    /// Заливает прямоугольник символом.
    pub fn fill(&mut self, r: Rect, ch: char, attr: Attr) {
        for y in r.a.y..r.b.y {
            self.write_char(r.a.x, y, ch, attr, r.width());
        }
    }

    /// Рисует тень справа и снизу от прямоугольника `r` (локальные координаты):
    /// 2 столбца справа и 1 строка снизу, со сдвигом — как в оригинале.
    pub fn shadow(&mut self, r: Rect) {
        // У 256-цветной палитры (фон рабочего стола — цвет xterm) тень тоже
        // 256-цветная: чёрный фон терминала мог бы оказаться светлее стола.
        let attr = match self.app_palette.first() {
            Some(&d) if crate::color::is_bg256(d) || crate::color::is_bg_rgb(d) => crate::color::SHADOW_ATTR_256,
            _ => SHADOW_ATTR,
        };
        let right = Rect::new(r.b.x, r.a.y + 1, r.b.x + 2, r.b.y + 1);
        let bottom = Rect::new(r.a.x + 2, r.b.y, r.b.x, r.b.y + 1);
        for rr in [right, bottom] {
            let abs = rr.moved(self.origin.x, self.origin.y).intersect(&self.clip);
            for y in abs.a.y..abs.b.y {
                for x in abs.a.x..abs.b.x {
                    let c = self.screen.get_mut(x as usize, y as usize);
                    c.attr = attr;
                }
            }
        }
    }

    /// Видна ли абсолютная точка в этом контексте (для отладки и курсора).
    pub fn clip(&self) -> Rect {
        self.clip
    }
}
