//! Общие поля представления (`ViewState`) и данные обмена (`Value`).

use super::*;

/// Общие поля любого представления (поля класса `TView`).
#[derive(Clone, Debug)]
pub struct ViewState {
    /// Уникальный идентификатор.
    pub id: ViewId,
    /// Левый верхний угол в координатах владельца.
    pub origin: Point,
    /// Размер.
    pub size: Point,
    /// Позиция курсора в локальных координатах.
    pub cursor: Point,
    /// Флаги состояния `sf::*`.
    pub state: u16,
    /// Флаги параметров `of::*`.
    pub options: u16,
    /// Режим изменения размера `gf::*`.
    pub grow_mode: u8,
    /// Режим перетаскивания `dm::*`.
    pub drag_mode: u8,
    /// Номер контекста справки (для строки состояния и справки).
    pub help_ctx: u16,
}

impl ViewState {
    /// Аналог конструктора `TView(bounds)`.
    pub fn new(bounds: Rect) -> Self {
        ViewState {
            id: next_id(),
            origin: bounds.a,
            size: bounds.size(),
            cursor: Point::default(),
            state: sf::VISIBLE,
            options: 0,
            grow_mode: 0,
            drag_mode: dm::LIMIT_LO_Y,
            help_ctx: HC_NO_CONTEXT,
        }
    }

    /// Границы в координатах владельца (`getBounds`).
    pub fn bounds(&self) -> Rect {
        Rect::from_origin_size(self.origin, self.size)
    }

    /// Границы в собственных координатах: (0,0)-(size) (`getExtent`).
    pub fn extent(&self) -> Rect {
        Rect::from_origin_size(Point::default(), self.size)
    }

    /// Установить границы (`setBounds`).
    pub fn set_bounds(&mut self, r: Rect) {
        self.origin = r.a;
        self.size = r.size();
    }

    /// Перевести точку из координат владельца в локальные (`makeLocal`).
    pub fn make_local(&self, p: Point) -> Point {
        p - self.origin
    }

    /// Установлен ли флаг состояния (`getState`).
    pub fn get_state(&self, flag: u16) -> bool {
        self.state & flag == flag
    }

    pub fn is_visible(&self) -> bool {
        self.state & sf::VISIBLE != 0
    }

    pub fn is_disabled(&self) -> bool {
        self.state & sf::DISABLED != 0
    }

    pub fn is_selected(&self) -> bool {
        self.state & sf::SELECTED != 0
    }

    pub fn is_focused(&self) -> bool {
        self.state & sf::FOCUSED != 0
    }

    pub fn is_active(&self) -> bool {
        self.state & sf::ACTIVE != 0
    }

    pub fn is_selectable(&self) -> bool {
        self.options & of::SELECTABLE != 0
    }

    /// Курсор: показать / скрыть / поставить / режим вставки.
    pub fn show_cursor(&mut self) {
        self.state |= sf::CURSOR_VIS;
    }
    pub fn hide_cursor(&mut self) {
        self.state &= !sf::CURSOR_VIS;
    }
    pub fn set_cursor(&mut self, x: i32, y: i32) {
        self.cursor = Point::new(x, y);
    }
    pub fn block_cursor(&mut self) {
        self.state |= sf::CURSOR_INS;
    }
    pub fn normal_cursor(&mut self) {
        self.state &= !sf::CURSOR_INS;
    }
}

/// Данные для обмена с элементами диалога (`getData`/`setData`).
///
/// В C++ данные передавались как сырой блок памяти (`void* rec`) нужного
/// размера (`dataSize()`). В Rust вместо этого используется типизированное
/// значение. Группа (диалог) возвращает `Value::List` со значениями своих
/// элементов в порядке вставки.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    None,
    /// Строка (строка ввода `InputLine`).
    Str(String),
    /// Битовая маска / номер (флажки `CheckBoxes`, переключатели `RadioButtons`).
    U32(u32),
    /// Беззнаковое 64-битное значение (например, полный RGB Attr).
    U64(u64),
    /// Номер элемента (список `ListBox`).
    Int(i64),
    /// Список значений (группа элементов).
    List(Vec<Value>),
}

impl Value {
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::U64(n) => Some(*n),
            Value::U32(n) => Some(*n as u64),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Value::U32(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }
}
