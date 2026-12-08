//! Политики размера, выравнивание и поля.

/// Как элемент относится к лишнему и недостающему месту по одной оси
/// (как `QSizePolicy::Policy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Policy {
    /// Ровно желаемый размер: не растёт и не сжимается (кнопка).
    Fixed,
    /// Не меньше желаемого, может расти.
    Minimum,
    /// Не больше желаемого, может сжиматься.
    Maximum,
    /// Желаемый размер — лучший, но можно и больше, и меньше.
    #[default]
    Preferred,
    /// Хочет как можно больше места (строка ввода по ширине, таблица).
    Expanding,
    /// Желаемый размер не важен: занять, сколько дадут.
    Ignored,
}

impl Policy {
    pub(super) fn can_grow(self) -> bool {
        !matches!(self, Policy::Fixed | Policy::Maximum)
    }
    pub(super) fn can_shrink(self) -> bool {
        !matches!(self, Policy::Fixed | Policy::Minimum)
    }
    pub(super) fn expanding(self) -> bool {
        matches!(self, Policy::Expanding | Policy::Ignored)
    }
}

/// Политики по ширине и высоте.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizePolicy {
    pub h: Policy,
    pub v: Policy,
}

impl SizePolicy {
    pub const fn new(h: Policy, v: Policy) -> Self {
        SizePolicy { h, v }
    }
    /// Не менять размер вовсе (кнопки).
    pub const FIXED: SizePolicy = SizePolicy::new(Policy::Fixed, Policy::Fixed);
    /// По умолчанию: по ширине — «желаемо», по высоте — ровно (одна строка).
    pub const PREFERRED: SizePolicy = SizePolicy::new(Policy::Preferred, Policy::Fixed);
    /// Тянуться по ширине, высота постоянная (строка ввода).
    pub const EXPANDING_H: SizePolicy = SizePolicy::new(Policy::Expanding, Policy::Fixed);
    /// Тянуться во все стороны (таблица, список, редактор).
    pub const EXPANDING: SizePolicy = SizePolicy::new(Policy::Expanding, Policy::Expanding);
}

impl Default for SizePolicy {
    fn default() -> Self {
        SizePolicy::PREFERRED
    }
}

/// Выравнивание элемента в отведённом ему месте.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Alignment {
    /// Занять всё место, если политика позволяет расти (по умолчанию).
    #[default]
    Fill,
    /// Желаемый размер, прижать к началу (влево / вверх).
    Start,
    /// Желаемый размер, по центру.
    Center,
    /// Желаемый размер, прижать к концу (вправо / вниз).
    End,
}

/// Поля вокруг содержимого раскладки.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Margins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
