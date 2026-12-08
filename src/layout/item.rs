//! Элемент раскладки: представление, вложенная раскладка или распорка.

use super::*;

#[derive(Debug)]
pub(super) enum Content {
    View(ViewId),
    Layout(Box<Layout>),
    Space,
}

/// Элемент раскладки: представление (по `ViewId`), вложенная раскладка
/// или распорка — с необязательными уточнениями размера.
///
/// Обычно создаётся неявно: `.add(id)`, `.add(HBox::new()…)`. Явно — через
/// [`item`], чтобы уточнить: `.add(item(table).stretch(2).min(20, 5))`.
#[derive(Debug)]
pub struct Item {
    pub(super) content: Content,
    pub(super) hint: (Option<i32>, Option<i32>),
    pub(super) min: (Option<i32>, Option<i32>),
    pub(super) max: (Option<i32>, Option<i32>),
    pub(super) policy: Option<SizePolicy>,
    pub(super) stretch: u16,
    pub(super) halign: Alignment,
    pub(super) valign: Alignment,
    /// Размер представления при первом расчёте (если у него нет `size_hint`).
    pub(super) natural: Option<Point>,
    /// Последнее измерение (для расстановки).
    pub(super) last: Option<Measure>,
}

/// Уточнить элемент: `item(id).stretch(2)`, `item(id).fixed_width(10)`…
pub fn item(x: impl Into<Item>) -> Item {
    x.into()
}

impl Item {
    pub(super) fn new(content: Content) -> Self {
        Item {
            content,
            hint: (None, None),
            min: (None, None),
            max: (None, None),
            policy: None,
            stretch: 0,
            halign: Alignment::Fill,
            valign: Alignment::Fill,
            natural: None,
            last: None,
        }
    }

    /// Коэффициент растяжения: лишнее место делится пропорционально им.
    pub fn stretch(mut self, f: u16) -> Self {
        self.stretch = f;
        self
    }
    /// Желаемый размер вместо `size_hint` представления.
    pub fn hint(mut self, w: i32, h: i32) -> Self {
        self.hint = (Some(w), Some(h));
        self
    }
    /// Минимальный размер.
    pub fn min(mut self, w: i32, h: i32) -> Self {
        self.min = (Some(w), Some(h));
        self
    }
    /// Максимальный размер.
    pub fn max(mut self, w: i32, h: i32) -> Self {
        self.max = (Some(w), Some(h));
        self
    }
    pub fn min_width(mut self, w: i32) -> Self {
        self.min.0 = Some(w);
        self
    }
    pub fn max_width(mut self, w: i32) -> Self {
        self.max.0 = Some(w);
        self
    }
    pub fn min_height(mut self, h: i32) -> Self {
        self.min.1 = Some(h);
        self
    }
    pub fn max_height(mut self, h: i32) -> Self {
        self.max.1 = Some(h);
        self
    }
    /// Ровно такой размер.
    pub fn fixed(self, w: i32, h: i32) -> Self {
        self.fixed_width(w).fixed_height(h)
    }
    /// Ровно такая ширина.
    pub fn fixed_width(mut self, w: i32) -> Self {
        self.hint.0 = Some(w);
        self.min.0 = Some(w);
        self.max.0 = Some(w);
        self
    }
    /// Ровно такая высота.
    pub fn fixed_height(mut self, h: i32) -> Self {
        self.hint.1 = Some(h);
        self.min.1 = Some(h);
        self.max.1 = Some(h);
        self
    }
    /// Политика размера вместо политики представления.
    pub fn policy(mut self, h: Policy, v: Policy) -> Self {
        self.policy = Some(SizePolicy::new(h, v));
        self
    }
    /// Тянуться во все стороны.
    pub fn expand(self) -> Self {
        self.policy(Policy::Expanding, Policy::Expanding)
    }
    /// Выравнивание по горизонтали (не `Fill` — занимать желаемую ширину).
    pub fn align_h(mut self, a: Alignment) -> Self {
        self.halign = a;
        self
    }
    /// Выравнивание по вертикали.
    pub fn align_v(mut self, a: Alignment) -> Self {
        self.valign = a;
        self
    }
    /// По центру в обе стороны.
    pub fn center(self) -> Self {
        self.align_h(Alignment::Center).align_v(Alignment::Center)
    }
}

impl From<ViewId> for Item {
    fn from(id: ViewId) -> Self {
        Item::new(Content::View(id))
    }
}

impl From<Layout> for Item {
    fn from(l: Layout) -> Self {
        Item::new(Content::Layout(Box::new(l)))
    }
}

/// Распорка: пустое место (как `QSpacerItem`).
///
/// В `HBox`/`VBox` удобнее методы `.space(n)` (ровно `n` клеток) и
/// `.stretch(f)` (пружина); `Spacer` нужен в сетке и для особых случаев.
#[derive(Clone, Copy, Debug)]
pub struct Spacer {
    pub size: Point,
    pub policy: SizePolicy,
}

impl Spacer {
    /// Распорка размера `w × h` с политиками.
    pub fn new(w: i32, h: i32, hp: Policy, vp: Policy) -> Self {
        Spacer { size: Point::new(w, h), policy: SizePolicy::new(hp, vp) }
    }
    /// Пружина по горизонтали: забирает лишнюю ширину.
    pub fn horizontal() -> Self {
        Spacer::new(0, 0, Policy::Expanding, Policy::Minimum)
    }
    /// Пружина по вертикали: забирает лишнюю высоту.
    pub fn vertical() -> Self {
        Spacer::new(0, 0, Policy::Minimum, Policy::Expanding)
    }
    /// Ровно `w × h`.
    pub fn fixed(w: i32, h: i32) -> Self {
        Spacer::new(w, h, Policy::Fixed, Policy::Fixed)
    }
}

impl From<Spacer> for Item {
    fn from(s: Spacer) -> Self {
        let mut i = Item::new(Content::Space);
        i.hint = (Some(s.size.x), Some(s.size.y));
        i.policy = Some(s.policy);
        i
    }
}
