//! Базовое представление (`TView`), контекст событий и контекст отрисовки.
//!
//! В C++ `TView` — базовый класс с виртуальными методами `draw()`,
//! `handleEvent()`, `setState()`, `getPalette()`, `valid()` и т.д.
//! В Rust это трейт [`View`]. Общие поля `TView` (`origin`, `size`, `state`,
//! `options`, `growMode`, ...) вынесены в структуру [`ViewState`], которую
//! каждое представление хранит у себя и отдаёт через `vs()`/`vs_mut()`.

use std::any::Any;
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::color::{Attr, AttrPair, ERROR_ATTR, SHADOW_ATTR};
use crate::drawbuf::{Cell, DrawBuffer, ScreenBuffer};
use crate::event::{Event, Info, Message};
use crate::geometry::{Point, Rect};
use crate::group::Group;

/// Уникальный идентификатор представления. В C++ представления
/// сравнивались по указателям; в Rust вместо указателей используются id.
pub type ViewId = u32;

static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// Выдаёт новый уникальный идентификатор.
pub fn next_id() -> ViewId {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Флаги состояния (`sfXXX`). Поле `ViewState::state`.
pub mod sf {
    /// Представление видимо.
    pub const VISIBLE: u16 = 0x001;
    /// Курсор видим.
    pub const CURSOR_VIS: u16 = 0x002;
    /// Курсор в режиме вставки (блочный).
    pub const CURSOR_INS: u16 = 0x004;
    /// У представления есть тень.
    pub const SHADOW: u16 = 0x008;
    /// Представление находится в активном окне.
    pub const ACTIVE: u16 = 0x010;
    /// Представление выбрано (текущее у владельца).
    pub const SELECTED: u16 = 0x020;
    /// Представление в фокусе (выбрано на всей цепочке до корня).
    pub const FOCUSED: u16 = 0x040;
    /// Окно перетаскивается мышью.
    pub const DRAGGING: u16 = 0x080;
    /// Представление недоступно.
    pub const DISABLED: u16 = 0x100;
    /// Представление выполняется модально.
    pub const MODAL: u16 = 0x200;
    /// Кнопка «по умолчанию».
    pub const DEFAULT: u16 = 0x400;
    /// Представление видно на экране.
    pub const EXPOSED: u16 = 0x800;
}

/// Флаги параметров (`ofXXX`). Поле `ViewState::options`.
pub mod of {
    /// Может получать фокус.
    pub const SELECTABLE: u16 = 0x001;
    /// При выборе поднимается наверх (окна).
    pub const TOP_SELECT: u16 = 0x002;
    /// Щелчок по невыбранному представлению не только выбирает его, но и обрабатывается.
    pub const FIRST_CLICK: u16 = 0x004;
    /// Есть рамка.
    pub const FRAMED: u16 = 0x008;
    /// Получает фокусные события ДО текущего представления владельца.
    pub const PRE_PROCESS: u16 = 0x010;
    /// Получает фокусные события ПОСЛЕ текущего представления владельца.
    pub const POST_PROCESS: u16 = 0x020;
    /// Буферизация (в этом порте не используется — всё рисуется в теневой буфер).
    pub const BUFFERED: u16 = 0x040;
    /// Участвует в «мозаике» и «каскаде» окон.
    pub const TILEABLE: u16 = 0x080;
    /// Центрировать по горизонтали при вставке.
    pub const CENTER_X: u16 = 0x100;
    /// Центрировать по вертикали при вставке.
    pub const CENTER_Y: u16 = 0x200;
    /// Центрировать по обеим осям.
    pub const CENTERED: u16 = 0x300;
    /// Проверять `valid()` при потере фокуса.
    pub const VALIDATE: u16 = 0x400;
}

/// Режимы изменения размера при изменении размера владельца (`gfXXX`).
pub mod gf {
    pub const GROW_LO_X: u8 = 0x01;
    pub const GROW_LO_Y: u8 = 0x02;
    pub const GROW_HI_X: u8 = 0x04;
    pub const GROW_HI_Y: u8 = 0x08;
    pub const GROW_ALL: u8 = 0x0F;
    /// Пропорциональное изменение (окна на рабочем столе).
    pub const GROW_REL: u8 = 0x10;
    /// Не ограничивать размер размером владельца.
    pub const FIXED: u8 = 0x20;
}

/// Режимы перетаскивания (`dmXXX`).
pub mod dm {
    pub const DRAG_MOVE: u8 = 0x01;
    pub const DRAG_GROW: u8 = 0x02;
    pub const DRAG_GROW_LEFT: u8 = 0x04;
    pub const LIMIT_LO_X: u8 = 0x10;
    pub const LIMIT_LO_Y: u8 = 0x20;
    pub const LIMIT_HI_X: u8 = 0x40;
    pub const LIMIT_HI_Y: u8 = 0x80;
    pub const LIMIT_ALL: u8 = 0xF0;
}

/// Справочный контекст «нет контекста» (`hcNoContext`).
pub const HC_NO_CONTEXT: u16 = 0;
/// Справочный контекст во время перетаскивания (`hcDragging`).
pub const HC_DRAGGING: u16 = 1;

mod ctx;
mod draw;
mod state;

pub(crate) use ctx::Msg;
pub use ctx::{CommandSet, Ctx, Phase, PlaceFn, Request, TimerId};
pub use draw::{DrawCtx, DIALOG_IN_WINDOW};
pub use state::{Value, ViewState};

/// Представление (аналог `TView`).
///
/// Обязательные методы: `vs`, `vs_mut`, `draw`, `as_any`, `as_any_mut`.
/// Для простых представлений их удобно получить макросом [`crate::impl_view_basics!`].
pub trait View: Any {
    /// Общие поля представления.
    fn vs(&self) -> &ViewState;
    fn vs_mut(&mut self) -> &mut ViewState;

    /// Нарисовать себя (`draw`). Представление должно закрасить всю свою область.
    fn draw(&self, dc: &mut DrawCtx);

    /// Обработать событие (`handleEvent`). По умолчанию — выбор щелчком мыши.
    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(self.vs(), ev, ctx);
    }

    /// Палитра (`getPalette`). Пустая палитра — номера цветов передаются владельцу как есть.
    fn palette(&self) -> &'static [u8] {
        &[]
    }

    /// Изменить флаг состояния (`setState`). Группы переопределяют этот метод,
    /// чтобы передать состояние детям.
    fn set_state(&mut self, flag: u16, enable: bool) {
        let vs = self.vs_mut();
        if enable {
            vs.state |= flag;
        } else {
            vs.state &= !flag;
        }
    }

    /// Можно ли завершить работу с представлением командой `command` (`valid`).
    fn valid(&mut self, _command: u16, _ctx: &mut Ctx) -> bool {
        true
    }

    /// Результат модального окна, запущенного этим представлением через
    /// [`Ctx::exec`]: `tag` — метка запроса, `command` — код завершения,
    /// `view` — само окно (его можно привести к нужному типу через `into_any`).
    fn exec_result(&mut self, _tag: u16, _command: u16, _view: Box<dyn View>, _ctx: &mut Ctx) {}

    /// Наблюдение за всеми событиями программы (см. `Program::event_monitor`).
    fn monitor_event(&mut self, _ev: &Event) {}

    /// Обновить разрешённые команды (`updateCommands`). Программа вызывает
    /// этот метод после каждого события: сначала у всех представлений вне
    /// фокуса, затем у представлений в фокусе — так команды «в фокусе» побеждают.
    fn update_commands(&self, _ctx: &mut Ctx) {}

    /// Изменить границы (`changeBounds`). Группы пересчитывают детей.
    fn change_bounds(&mut self, bounds: Rect) {
        self.vs_mut().set_bounds(bounds);
    }

    /// Желаемый размер для раскладок ([`crate::layout`]): у кнопки — по
    /// надписи, у строки ввода — по длине. `None` — взять размер, который
    /// был у представления при создании.
    fn size_hint(&self) -> Option<Point> {
        None
    }

    /// Как представление тянется в раскладке. По умолчанию — по ширине
    /// «желаемо», по высоте ровно.
    fn size_policy(&self) -> crate::layout::SizePolicy {
        crate::layout::SizePolicy::default()
    }

    /// Минимальный и максимальный размер (`sizeLimits`).
    fn size_limits(&self, owner_size: Point) -> (Point, Point) {
        let max = if self.vs().grow_mode & gf::FIXED != 0 { Point::new(i32::MAX, i32::MAX) } else { owner_size };
        (Point::new(0, 0), max)
    }

    /// Есть ли у представления данные для `get_data`/`set_data` (`dataSize() > 0`).
    fn has_data(&self) -> bool {
        false
    }
    /// Получить данные (`getData`).
    fn get_data(&self) -> Value {
        Value::None
    }
    /// Установить данные (`setData`).
    fn set_data(&mut self, _value: &Value) {}

    /// Всплывающая подсказка для точки `local` (координаты представления),
    /// когда над ней задерживают мышь. По умолчанию — нет; простую
    /// подсказку для любого представления задаёт `Program::set_tooltip`.
    fn tooltip_at(&self, _local: Point) -> Option<String> {
        None
    }

    /// Текущий контекст справки (`getHelpCtx`).
    fn help_ctx(&self) -> u16 {
        if self.vs().state & sf::DRAGGING != 0 {
            HC_DRAGGING
        } else {
            self.vs().help_ctx
        }
    }

    /// Представление — линия-разделитель: группа рисует такие после всех
    /// остальных детей и соединяет их между собой и с символами рамок
    /// ([`crate::boxdraw`]). Пример — [`crate::widgets::Line`].
    fn joins_lines(&self) -> bool {
        false
    }

    /// Отрезок линии (для `joins_lines() == true`) в координатах владельца.
    /// `owner` — контекст отрисовки владельца, где всё остальное уже
    /// нарисовано: по нему можно найти рамку, к которой тянуть линию.
    fn line_segment(&self, _owner: &mut DrawCtx) -> Option<crate::boxdraw::Segment> {
        None
    }

    /// Если представление — окно (или построено вокруг окна), вернуть его.
    /// Программа по этому узнаёт флаги активного окна для команд
    /// `cm::CLOSE`, `cm::ZOOM`, `cm::RESIZE`.
    fn as_window(&self) -> Option<&crate::widgets::Window> {
        None
    }

    /// То же для изменения (например, восстановить распахнутое окно из
    /// настроек — [`crate::settings`]).
    fn as_window_mut(&mut self) -> Option<&mut crate::widgets::Window> {
        None
    }

    /// Если представление — группа (или содержит группу), вернуть её.
    fn as_group(&self) -> Option<&Group> {
        None
    }
    fn as_group_mut(&mut self) -> Option<&mut Group> {
        None
    }

    /// Для приведения типов (`dynamic_cast`).
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// Превратить `Box<dyn View>` обратно в `Box<dyn Any>` (для `downcast`).
    fn into_any(self: Box<Self>) -> Box<dyn Any>;

    /// Содержит ли поддерево представление с данным id.
    fn contains_id(&self, id: ViewId) -> bool {
        if self.vs().id == id {
            return true;
        }
        self.as_group().map(|g| g.children.iter().any(|c| c.contains_id(id))).unwrap_or(false)
    }
}

/// Поведение `TView::handleEvent` по умолчанию: щелчок мышью по невыбранному
/// представлению делает его текущим. Если у представления нет `of::FIRST_CLICK`,
/// щелчок на этом и заканчивается (событие очищается).
pub fn default_handle_event(vs: &ViewState, ev: &mut Event, ctx: &mut Ctx) {
    if let Event::MouseDown(_) = ev {
        if !vs.is_selected() && vs.is_selectable() && !vs.is_disabled() {
            ctx.select(vs.id);
            if vs.options & of::FIRST_CLICK == 0 {
                ev.clear();
            }
        }
    }
}

/// Пересчёт границ представления при изменении размера владельца на `delta`
/// (порт `TView::calcBounds`). `owner_size` — НОВЫЙ размер владельца.
pub fn calc_bounds(v: &dyn View, delta: Point, owner_size: Point) -> Rect {
    let vs = v.vs();
    let mut b = vs.bounds();
    let gm = vs.grow_mode;
    let grow = |i: &mut i32, s: i32, d: i32| {
        if gm & gf::GROW_REL != 0 {
            let old = s - d;
            if old != 0 {
                *i = (*i * s + (old >> 1)) / old;
            }
        } else {
            *i += d;
        }
    };
    if gm & gf::GROW_LO_X != 0 {
        grow(&mut b.a.x, owner_size.x, delta.x);
    }
    if gm & gf::GROW_HI_X != 0 {
        grow(&mut b.b.x, owner_size.x, delta.x);
    }
    if gm & gf::GROW_LO_Y != 0 {
        grow(&mut b.a.y, owner_size.y, delta.y);
    }
    if gm & gf::GROW_HI_Y != 0 {
        grow(&mut b.b.y, owner_size.y, delta.y);
    }
    let (min, max) = v.size_limits(owner_size);
    b.b.x = b.a.x + (b.b.x - b.a.x).clamp(min.x, max.x.max(min.x));
    b.b.y = b.a.y + (b.b.y - b.a.y).clamp(min.y, max.y.max(min.y));
    b
}

/// Реализует обязательные методы трейта `View` для структуры,
/// у которой есть поле `vs: ViewState`.
///
/// ```ignore
/// impl View for MyView {
///     tvision::impl_view_basics!();
///     fn draw(&self, dc: &mut DrawCtx) { ... }
/// }
/// ```
#[macro_export]
macro_rules! impl_view_basics {
    () => {
        fn vs(&self) -> &$crate::ViewState {
            &self.vs
        }
        fn vs_mut(&mut self) -> &mut $crate::ViewState {
            &mut self.vs
        }
        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }
        fn into_any(self: Box<Self>) -> Box<dyn ::std::any::Any> {
            self
        }
    };
}

/// Реализует обязательные методы трейта `View` для структуры, построенной
/// вокруг группы (поле `$g: Group`): окна, диалоги, рабочий стол.
/// Состояние, отрисовка, изменение границ и данные делегируются группе.
#[macro_export]
macro_rules! impl_group_basics {
    ($($g:ident).+) => {
        $crate::impl_group_core!($($g).+);
        fn has_data(&self) -> bool {
            self.$($g).+.has_data()
        }
        fn get_data(&self) -> $crate::Value {
            self.$($g).+.get_data()
        }
        fn set_data(&mut self, value: &$crate::Value) {
            self.$($g).+.set_data(value)
        }
    };
}

/// Как [`impl_group_basics!`], но без методов данных (`has_data`/`get_data`/
/// `set_data`) — для групп, у которых данные свои (например, `FileDialog`).
#[macro_export]
macro_rules! impl_group_core {
    ($($g:ident).+) => {
        fn vs(&self) -> &$crate::ViewState {
            &self.$($g).+.vs
        }
        fn vs_mut(&mut self) -> &mut $crate::ViewState {
            &mut self.$($g).+.vs
        }
        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }
        fn into_any(self: Box<Self>) -> Box<dyn ::std::any::Any> {
            self
        }
        fn as_group(&self) -> Option<&$crate::Group> {
            Some(&self.$($g).+)
        }
        fn as_group_mut(&mut self) -> Option<&mut $crate::Group> {
            Some(&mut self.$($g).+)
        }
        fn change_bounds(&mut self, bounds: $crate::Rect) {
            self.$($g).+.change_bounds(bounds)
        }
        fn help_ctx(&self) -> u16 {
            self.$($g).+.help_ctx()
        }
    };
}

/// Как [`impl_view_basics!`], но `ViewState` берётся из вложенного поля
/// (`self.$f.vs`). Удобно для представлений-«обёрток»: `Memo` вокруг
/// `Editor`, `FileList` вокруг `ListBox` и т.п. — аналог наследования в C++.
#[macro_export]
macro_rules! impl_view_basics_field {
    ($f:ident) => {
        fn vs(&self) -> &$crate::ViewState {
            &self.$f.vs
        }
        fn vs_mut(&mut self) -> &mut $crate::ViewState {
            &mut self.$f.vs
        }
        fn as_any(&self) -> &dyn ::std::any::Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
            self
        }
        fn into_any(self: Box<Self>) -> Box<dyn ::std::any::Any> {
            self
        }
    };
}

/// Пять одинаковых методов окна-обёртки (внутренний макрос библиотеки):
/// `as_window`, `as_window_mut`, `draw`, `palette`, `set_state`.
///
/// * `impl_window_wrapper!(win)` — у типа есть поле `win: Window`;
/// * `impl_window_wrapper!(dialog dlg)` — поле `dlg: Dialog`.
macro_rules! impl_window_wrapper {
    ($w:ident) => {
        fn as_window(&self) -> Option<&$crate::widgets::Window> {
            Some(&self.$w)
        }
        fn as_window_mut(&mut self) -> Option<&mut $crate::widgets::Window> {
            Some(&mut self.$w)
        }
        fn draw(&self, dc: &mut $crate::view::DrawCtx) {
            self.$w.draw_window(dc);
        }
        fn palette(&self) -> &'static [u8] {
            self.$w.palette
        }
        fn set_state(&mut self, flag: u16, enable: bool) {
            self.$w.set_window_state(flag, enable);
        }
    };
    (dialog $d:ident) => {
        fn as_window(&self) -> Option<&$crate::widgets::Window> {
            Some(&self.$d.win)
        }
        fn as_window_mut(&mut self) -> Option<&mut $crate::widgets::Window> {
            Some(&mut self.$d.win)
        }
        fn draw(&self, dc: &mut $crate::view::DrawCtx) {
            self.$d.draw(dc);
        }
        fn palette(&self) -> &'static [u8] {
            self.$d.palette()
        }
        fn set_state(&mut self, flag: u16, enable: bool) {
            self.$d.set_state(flag, enable);
        }
    };
}
pub(crate) use impl_window_wrapper;
