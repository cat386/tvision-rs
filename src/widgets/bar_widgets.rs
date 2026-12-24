//! Однострочный контейнер для строки меню и строки состояния.

use crate::color::palettes;
use crate::event::{Event, Key, Mods};
use crate::geometry::Rect;
use crate::view::{sf, Ctx, DrawCtx, Phase, View, ViewId};
use crate::Group;

/// Выравнивание внутри места, оставшегося после штатных пунктов.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarAlignment {
    Left,
    #[default]
    Right,
}

/// Контейнер однострочных виджетов фиксированной ширины.
/// При нехватке места скрывается хвост списка. Штатные пункты имеют приоритет.
///
/// Щелчок выбирает дочерний виджет. Из кода можно передать ему фокус через
/// [`crate::Program::focus`] по идентификатору, возвращённому [`Self::add`].
/// Tab и Shift+Tab обходят видимые доступные элементы, Esc возвращает
/// фокус рабочему столу. Штатные сочетания клавиш обрабатываются первыми.
pub struct BarWidgets {
    pub(crate) group: Group,
    entries: Vec<(ViewId, i32)>,
    alignment: BarAlignment,
}

impl BarWidgets {
    pub fn new(alignment: BarAlignment) -> Self {
        Self { group: Group::new(Rect::default()), entries: Vec::new(), alignment }
    }

    /// Ширина задаётся в экранных колонках. Кнопкам подходит `bf::COMPACT`.
    pub fn add(&mut self, widget: impl View, width: i32) -> ViewId {
        let id = self.group.add(widget);
        self.entries.push((id, width.max(1)));
        id
    }

    pub(crate) fn layout(&mut self, bounds: Rect, reserved: i32) {
        self.group.vs.set_bounds(bounds);
        let width = bounds.size().x.max(0);
        let limit = reserved.clamp(0, width);
        let available = width - limit;
        self.entries.retain(|(id, _)| self.group.child(*id).is_some());
        let mut used = 0;
        let mut count = 0;
        for &(_, width) in &self.entries {
            if width > available - used {
                break;
            }
            used += width;
            count += 1;
        }
        let mut x = match self.alignment {
            BarAlignment::Left => limit,
            BarAlignment::Right => width - used,
        };
        for (i, &(id, width)) in self.entries.iter().enumerate() {
            let Some(view) = self.group.view_mut(id) else { continue };
            if view.vs().is_visible() != (i < count) {
                view.set_state(sf::VISIBLE, i < count);
            }
            if i < count {
                let rect = Rect::new(x, 0, x + width, 1);
                if view.vs().bounds() != rect {
                    view.change_bounds(rect);
                }
                x += width;
            }
        }
        if self.group.current_view().is_none_or(|view| !view.vs().is_visible() || view.vs().is_disabled() || !view.vs().is_selectable()) {
            self.group.reset_current();
        }
    }

    pub(crate) fn first_x(&self, fallback: i32) -> i32 {
        self.group.children.iter().filter(|view| view.vs().is_visible()).map(|view| view.vs().origin.x).min().unwrap_or(fallback)
    }

    pub(crate) fn draw(&self, dc: &mut DrawCtx) {
        self.group.draw_children(&mut dc.sub_root(self.group.vs.extent(), palettes::GRAY_DIALOG));
    }

    pub(crate) fn handle(&mut self, bar: ViewId, event: &mut Event, ctx: &mut Ctx) -> bool {
        let mut focus_on_click = false;
        if event.is_mouse() {
            let capture = ctx.mouse_grab.is_some_and(|id| self.group.children.iter().any(|child| child.contains_id(id)));
            if !capture {
                if ctx.phase == Phase::PreProcess || ctx.mouse_grab.is_some() {
                    return false;
                }
                let pos = self.group.vs.make_local(event.mouse().unwrap().pos);
                let Some(i) = self.group.children.iter().rposition(|view| view.vs().is_visible() && view.vs().bounds().contains(pos)) else {
                    return false;
                };
                let view = &self.group.children[i];
                if matches!(event, Event::MouseDown(_)) && view.vs().is_selectable() && !view.vs().is_disabled() {
                    self.group.set_current(Some(i), ctx);
                    ctx.select(bar);
                    focus_on_click = !self.group.vs.is_focused();
                    if focus_on_click {
                        // The owner applies the selection after dispatch. Give the
                        // child focus now so the first click can also activate it.
                        self.group.set_group_state(sf::FOCUSED, true);
                    }
                }
            }
        } else if ctx.phase != Phase::Focused || !self.group.vs.is_focused() {
            return false;
        } else if let Event::KeyDown(key) = event {
            match key.key {
                Key::Esc if key.mods == Mods::NONE => {
                    ctx.with_program(|app| app.focus(app.desktop().group.vs.id));
                    event.clear();
                    return true;
                }
                Key::Tab | Key::BackTab if !key.mods.ctrl && !key.mods.alt => {
                    self.group.select_next(key.key == Key::Tab && !key.mods.shift, ctx);
                    event.clear();
                    return true;
                }
                _ => {}
            }
        }
        if event.is_mouse() {
            self.group.handle_group_event(event, ctx);
        } else if let Some(i) = self.group.current {
            self.group.dispatch(i, event, ctx);
        }
        if focus_on_click {
            self.group.set_group_state(sf::FOCUSED, false);
        }
        // A click in the widget area belongs to that area even if the child
        // is a passive indicator.
        if event.is_mouse() {
            event.clear();
        }
        event.is_nothing()
    }
}
