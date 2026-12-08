//! Раскладка: построители `HBox`, `VBox`, `Grid`, `Form` и публичные методы.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    HBox,
    VBox,
    Grid,
}

/// Результат измерения элемента.
#[derive(Clone, Copy, Debug)]
pub(super) struct Measure {
    pub(super) x: Ax,
    pub(super) y: Ax,
    /// Распорка: промежуток `spacing` рядом с ней не ставится.
    pub(super) spacer: bool,
    /// Скрытое представление: места не занимает вовсе.
    pub(super) hidden: bool,
}

/// Раскладка: строка ([`HBox`]), столбец ([`VBox`]), сетка ([`Grid`]) или
/// форма «подпись — поле» ([`Form`]).
///
/// Создаётся построителями `HBox::new()`, `VBox::new()`, `Grid::new()`,
/// `Form::new()`; ставится в окно `Window::set_layout` /
/// `Dialog::set_layout` (или в любую группу — `Group::set_layout`) и
/// дальше пересчитывается сама при каждом изменении размера.
#[derive(Debug)]
pub struct Layout {
    pub(super) kind: Kind,
    pub(super) items: Vec<Item>,
    /// Для сетки: (строка, столбец, строк, столбцов) каждого элемента.
    pub(super) cells: Vec<(usize, usize, usize, usize)>,
    pub(super) spacing: Point,
    pub(super) margins: Margins,
    pub(super) col_stretch: Vec<u16>,
    pub(super) row_stretch: Vec<u16>,
    /// Для формы: следующая строка.
    pub(super) next_row: usize,
    /// Отступ от края группы (у окна — 1, рамка).
    pub(crate) inset: i32,
    /// Минимальный размер при последнем расчёте (для `size_limits` окна).
    pub(crate) last_min: Point,
}

/// Строка: элементы слева направо (как `QHBoxLayout`).
pub struct HBox;
/// Столбец: элементы сверху вниз (как `QVBoxLayout`).
pub struct VBox;
/// Сетка: элементы по строкам и столбцам, можно на несколько клеток
/// (как `QGridLayout`).
pub struct Grid;
/// Форма: строки «подпись — поле»; столбец подписей по самой длинной,
/// поля забирают остальную ширину (как `QFormLayout`).
pub struct Form;

impl HBox {
    /// Промежуток между элементами — 1 клетка.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Layout {
        Layout::new(Kind::HBox, Point::new(1, 0))
    }
}
impl VBox {
    /// Промежуток между элементами — 0 (строки вплотную).
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Layout {
        Layout::new(Kind::VBox, Point::new(0, 0))
    }
}
impl Grid {
    /// Промежутки: 1 между столбцами, 0 между строками.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Layout {
        Layout::new(Kind::Grid, Point::new(1, 0))
    }
}
impl Form {
    /// Промежутки: 1 между подписью и полем и 1 между строками (как
    /// в диалогах Turbo Vision).
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Layout {
        let mut l = Layout::new(Kind::Grid, Point::new(1, 1));
        l.col_stretch = vec![0, 1];
        l
    }
}

impl Layout {
    pub(super) fn new(kind: Kind, spacing: Point) -> Layout {
        Layout {
            kind,
            items: Vec::new(),
            cells: Vec::new(),
            spacing,
            margins: Margins::default(),
            col_stretch: Vec::new(),
            row_stretch: Vec::new(),
            next_row: 0,
            inset: 0,
            last_min: Point::default(),
        }
    }

    // ---------- построение ----------

    /// Добавить элемент: `ViewId`, вложенную раскладку, [`Spacer`] или
    /// [`item`]. В сетке — в новую строку, в первый столбец.
    // Построитель (`self` по значению), а не оператор `+` — имя сохранено ради API.
    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, x: impl Into<Item>) -> Layout {
        let it = x.into();
        if self.kind == Kind::Grid {
            let r = self.next_row;
            self.next_row += 1;
            self.cells.push((r, 0, 1, 1));
        }
        self.items.push(it);
        self
    }

    /// Пружина с коэффициентом `f`: забирает лишнее место (как `addStretch`).
    pub fn stretch(self, f: u16) -> Layout {
        let sp = match self.kind {
            Kind::VBox => Spacer::vertical(),
            _ => Spacer::horizontal(),
        };
        self.add(item(sp).stretch(f.max(1)))
    }

    /// Пустое место ровно `n` клеток вдоль раскладки (как `addSpacing`).
    pub fn space(self, n: i32) -> Layout {
        let sp = match self.kind {
            Kind::VBox => Spacer::new(0, n, Policy::Minimum, Policy::Fixed),
            _ => Spacer::new(n, 0, Policy::Fixed, Policy::Minimum),
        };
        self.add(sp)
    }

    /// Промежуток между элементами. В сетке и форме — между столбцами и
    /// между строками сразу.
    pub fn spacing(mut self, n: i32) -> Layout {
        match self.kind {
            Kind::HBox => self.spacing.x = n,
            Kind::VBox => self.spacing.y = n,
            Kind::Grid => self.spacing = Point::new(n, n),
        }
        self
    }
    /// Промежуток между столбцами (сетка, форма).
    pub fn hspacing(mut self, n: i32) -> Layout {
        self.spacing.x = n;
        self
    }
    /// Промежуток между строками (сетка, форма).
    pub fn vspacing(mut self, n: i32) -> Layout {
        self.spacing.y = n;
        self
    }

    /// Поля: слева, сверху, справа, снизу.
    pub fn margins(mut self, left: i32, top: i32, right: i32, bottom: i32) -> Layout {
        self.margins = Margins { left, top, right, bottom };
        self
    }
    /// Одинаковые поля со всех сторон.
    pub fn margin(self, n: i32) -> Layout {
        self.margins(n, n, n, n)
    }

    /// Сетка: элемент в клетку (`строка`, `столбец`).
    pub fn cell(self, row: usize, col: usize, x: impl Into<Item>) -> Layout {
        self.span(row, col, 1, 1, x)
    }
    /// Сетка: элемент на `rows × cols` клеток, начиная с (`строка`, `столбец`).
    pub fn span(mut self, row: usize, col: usize, rows: usize, cols: usize, x: impl Into<Item>) -> Layout {
        self.items.push(x.into());
        self.cells.push((row, col, rows.max(1), cols.max(1)));
        self.next_row = self.next_row.max(row + rows.max(1));
        self
    }
    /// Сетка: коэффициент растяжения столбца.
    pub fn col_stretch(mut self, col: usize, f: u16) -> Layout {
        if self.col_stretch.len() <= col {
            self.col_stretch.resize(col + 1, 0);
        }
        self.col_stretch[col] = f;
        self
    }
    /// Сетка: коэффициент растяжения строки.
    pub fn row_stretch(mut self, row: usize, f: u16) -> Layout {
        if self.row_stretch.len() <= row {
            self.row_stretch.resize(row + 1, 0);
        }
        self.row_stretch[row] = f;
        self
    }

    /// Форма: строка «подпись — поле».
    pub fn row(mut self, label: impl Into<Item>, field: impl Into<Item>) -> Layout {
        let r = self.next_row;
        self = self.span(r, 0, 1, 1, item(label).align_v(Alignment::Start));
        self.span(r, 1, 1, 1, field)
    }
    /// Форма: элемент на всю ширину (оба столбца).
    pub fn row_wide(self, x: impl Into<Item>) -> Layout {
        let r = self.next_row;
        self.span(r, 0, 1, 2, x)
    }

    // ---------- расчёт ----------

    /// Желаемый размер раскладки (с полями).
    pub fn size_hint(&mut self, g: &Group) -> Point {
        let m = self.measure(g);
        Point::new(m.x.hint, m.y.hint)
    }

    /// Минимальный размер раскладки (с полями).
    pub fn min_size(&mut self, g: &Group) -> Point {
        let m = self.measure(g);
        Point::new(m.x.min, m.y.min)
    }

    /// Рассчитать и расставить представления группы `g` в прямоугольнике
    /// `r` (координаты группы). Обычно вызывать не нужно: это делает
    /// окно при каждом изменении размера.
    pub fn apply(&mut self, g: &mut Group, r: Rect) {
        let m = self.measure(g);
        self.last_min = Point::new(m.x.min, m.y.min);
        let mut out = Vec::new();
        self.place(r, &mut out);
        for (id, b) in out {
            if let Some(v) = g.view_mut(id) {
                if v.vs().bounds() != b {
                    v.change_bounds(b);
                }
            }
        }
    }

    /// Где окажется каждое представление (без изменения группы) — для
    /// тестов и отладки.
    pub fn geometry(&mut self, g: &Group, r: Rect) -> Vec<(ViewId, Rect)> {
        self.measure(g);
        let mut out = Vec::new();
        self.place(r, &mut out);
        out
    }
}
