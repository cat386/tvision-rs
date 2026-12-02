//! Вкладки (`TabView`): несколько страниц в одном окне или диалоге.
//!
//! ```text
//! ╔═[■]════════════ Параметры ══════════════╗
//! ║  Общие │ Редактор │ Цвета               ║   ← строка заголовков
//! ║ ═══════┴──────────┴──────────────────── ║   ← линия; под активной — двойная
//! ║  Имя:  [Иван            ]               ║
//! ║  [X] Сохранять при выходе               ║   ← страница «Общие»
//! ║                                         ║
//! ║                 [  OK  ] [Отмена]       ║
//! ╚═════════════════════════════════════════╝
//! ```
//!
//! Каждая страница — обычная группа ([`Group`]): в неё добавляют элементы
//! так же, как в диалог. Видна только страница активной вкладки, остальные
//! скрыты (флаг `sf::VISIBLE` снят), поэтому они не рисуются, не получают
//! мышь и пропускаются при переходе по Tab.
//!
//! Управление:
//!
//! * **Ctrl+PgDn / Ctrl+PgUp** — следующая / предыдущая вкладка (работает,
//!   даже если фокус на кнопке под вкладками);
//! * **Alt+буква** — вкладка с этой горячей буквой (`"~Р~едактор"`);
//! * **щелчок** по заголовку, **колесо мыши** над строкой заголовков;
//! * **Tab / Shift+Tab** ходит по элементам страницы, а с последнего
//!   (первого) элемента — дальше по диалогу, к кнопкам.
//!
//! При смене вкладки владельцу рассылается сообщение `cm::TAB_CHANGED` с
//! `Info::Text { id, text }`: `id` — вкладки, `text` — заголовок новой
//! вкладки без тильд. Данные (`get_data`/`set_data`) — список данных
//! страниц по порядку, у каждой страницы — список данных её элементов.
//!
//! ```no_run
//! use tvision::*;
//!
//! let mut d = Dialog::centered(50, 14, "Параметры");
//! let mut tabs = TabView::new(Rect::new(2, 2, 48, 10));
//! let general = tabs.add_tab("~О~бщие");
//! // Координаты элементов — внутри страницы: (0, 0) — левый верхний угол
//! // под строкой заголовков.
//! tabs.page_mut(general).add(StaticText::new(Rect::new(1, 1, 30, 2), "Первая страница"));
//! let editor = tabs.add_tab("~Р~едактор");
//! tabs.page_mut(editor).add(CheckBoxes::check_boxes(Rect::new(1, 1, 30, 3), &["Автоотступ", "Табуляция"]));
//! d.add(tabs);
//! ```

use crate::boxdraw;
use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods, MouseEvent};
use crate::geometry::{Point, Rect};
use crate::group::Group;
use crate::layout::{Policy, SizePolicy};
use crate::text::{cstr_width, hotkey, same_hotkey, strip_tildes};
use crate::view::{gf, of, sf, Ctx, DrawCtx, Phase, View, ViewId};

/// Цвета строки заголовков — номера цветов **диалога** (палитра серого
/// диалога, 32 цвета). Если вкладки лежат в обычном окне, номера сами
/// переводятся в цвета окна (см. [`crate::view::DIALOG_IN_WINDOW`]).
///
/// 1 — заголовок неактивной вкладки (как текст флажков), 2 — активная
/// вкладка, когда вкладки в фокусе (как курсор списка), 3 — активная
/// вкладка без фокуса (как выбранный элемент списка), 4 — горячая буква,
/// 5 — линия (цвет пассивной рамки), 6 — запрещённая вкладка, 7 — фон
/// страницы (обычный текст диалога).
pub const TAB_VIEW_PALETTE: &[u8] = b"\x10\x1B\x1C\x12\x01\x1F\x06";

/// Высота строки заголовков вместе с линией под ней.
const HEADER: i32 = 2;

/// Одна вкладка: заголовок и страница.
struct Tab {
    /// Заголовок с горячей буквой: `"~О~бщие"`.
    title: String,
    /// Id страницы (группы) среди детей вкладок.
    page: ViewId,
    /// Запрещённую вкладку нельзя выбрать.
    disabled: bool,
}

/// Вкладки. Внутри — группа, детьми которой являются страницы.
pub struct TabView {
    /// Группа страниц. Сам `TabView` — тоже группа (см. `impl_group_basics!`).
    pub group: Group,
    tabs: Vec<Tab>,
    /// Номер активной вкладки.
    active: usize,
    /// Высота шапки: 2 (заголовки + линия) или 1 (без линии).
    header: i32,
}

impl TabView {
    /// Пустые вкладки в прямоугольнике `bounds` (координаты владельца).
    /// Страницы добавляются через [`TabView::add_tab`].
    pub fn new(bounds: Rect) -> Self {
        let mut group = Group::new(bounds);
        // SELECTABLE — вкладки получают фокус (а через них — элементы
        // страницы). FIRST_CLICK — щелчок по невыбранным вкладкам не только
        // даёт им фокус, но и доходит до элемента под мышью.
        // POST_PROCESS — Ctrl+PgUp/PgDn и Alt+буква работают, даже когда
        // фокус у соседнего элемента диалога (например, у кнопки OK).
        group.vs.options |= of::SELECTABLE | of::FIRST_CLICK | of::POST_PROCESS;
        TabView { group, tabs: Vec::new(), active: 0, header: HEADER }
    }

    /// Без линии под заголовками: шапка занимает одну строку (для тесных
    /// диалогов).
    pub fn compact(mut self) -> Self {
        self.header = 1;
        let r = self.page_rect();
        for t in &self.tabs {
            if let Some(p) = self.group.view_mut(t.page) {
                p.change_bounds(r);
            }
        }
        self
    }

    /// Id вкладок (для `find`/`find_mut` и сообщений `cm::TAB_CHANGED`).
    pub fn id(&self) -> ViewId {
        self.group.vs.id
    }

    /// Прямоугольник страницы в координатах вкладок: всё под шапкой.
    pub fn page_rect(&self) -> Rect {
        let s = self.group.vs.size;
        Rect::new(0, self.header.min(s.y), s.x, s.y)
    }

    /// Размер страницы — удобно, чтобы расставлять на ней элементы.
    pub fn page_size(&self) -> Point {
        self.page_rect().size()
    }

    /// Добавить вкладку с заголовком `title` (горячая буква — в тильдах).
    /// Возвращает номер вкладки. Первая добавленная вкладка — активная.
    pub fn add_tab(&mut self, title: &str) -> usize {
        let mut page = Group::new(self.page_rect());
        // Страница тянется вместе со вкладками, если те меняют размер.
        page.vs.grow_mode = gf::GROW_HI_X | gf::GROW_HI_Y;
        page.vs.options |= of::SELECTABLE;
        if !self.tabs.is_empty() {
            // Все страницы, кроме активной, скрыты. Скрытую страницу
            // `Group::insert` не делает текущей.
            page.vs.state &= !sf::VISIBLE;
        }
        let id = self.group.insert(Box::new(page));
        self.tabs.push(Tab { title: title.to_string(), page: id, disabled: false });
        self.tabs.len() - 1
    }

    /// Число вкладок.
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// Нет ни одной вкладки.
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Номер активной вкладки.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Заголовок вкладки (с тильдами).
    pub fn title(&self, i: usize) -> Option<&str> {
        self.tabs.get(i).map(|t| t.title.as_str())
    }

    /// Сменить заголовок вкладки (например, «Файл*» после изменения).
    pub fn set_title(&mut self, i: usize, title: &str) {
        if let Some(t) = self.tabs.get_mut(i) {
            t.title = title.to_string();
        }
    }

    /// Id страницы вкладки `i`.
    pub fn page_id(&self, i: usize) -> Option<ViewId> {
        self.tabs.get(i).map(|t| t.page)
    }

    /// Страница вкладки `i` — в неё добавляют элементы.
    ///
    /// # Panics
    /// Если вкладки с таким номером нет.
    pub fn page_mut(&mut self, i: usize) -> &mut Group {
        let id = self.tabs[i].page;
        self.group.find_mut::<Group>(id).expect("страница вкладки")
    }

    /// Страница вкладки `i` (только чтение).
    pub fn page(&self, i: usize) -> Option<&Group> {
        self.tabs.get(i).and_then(|t| self.group.find::<Group>(t.page))
    }

    /// Запретить (или разрешить) вкладку. Активную вкладку запретить нельзя.
    pub fn set_tab_disabled(&mut self, i: usize, disabled: bool) {
        if i != self.active {
            if let Some(t) = self.tabs.get_mut(i) {
                t.disabled = disabled;
            }
        }
    }

    /// Запрещена ли вкладка.
    pub fn is_tab_disabled(&self, i: usize) -> bool {
        self.tabs.get(i).is_some_and(|t| t.disabled)
    }

    /// Сделать вкладку `i` активной без сообщений — при построении
    /// диалога, до его показа. Во время работы используйте
    /// [`TabView::select_tab`].
    pub fn set_active(&mut self, i: usize) {
        if i >= self.tabs.len() || self.tabs[i].disabled {
            return;
        }
        self.show_page(i);
        let idx = self.group.index_of(self.tabs[i].page);
        self.group.set_current_raw(idx);
    }

    /// Сделать вкладку `i` активной из обработчика событий: фокус
    /// переходит на её страницу, владельцу уходит `cm::TAB_CHANGED`
    /// (`Info::Text` с id вкладок и заголовком новой вкладки).
    /// Возвращает `false`, если вкладку выбрать нельзя (нет такой,
    /// запрещена или элемент текущей страницы не прошёл проверку `valid`).
    pub fn select_tab(&mut self, i: usize, ctx: &mut Ctx) -> bool {
        if i >= self.tabs.len() || self.tabs[i].disabled {
            return false;
        }
        if i == self.active {
            return true;
        }
        // Как при уходе с элемента по Tab: элемент с `of::VALIDATE` может
        // не отпустить фокус (например, строка ввода с неверным числом).
        if !self.group.valid(cm::RELEASED_FOCUS, ctx) {
            return false;
        }
        self.show_page(i);
        let idx = self.group.index_of(self.tabs[i].page);
        self.group.set_current(idx, ctx);
        // Слушателям сразу нужен заголовок (например, чтобы показать его в
        // подсказке), а id — чтобы отличить одни вкладки от других.
        ctx.message(cm::TAB_CHANGED, Info::Text { id: self.id(), text: strip_tildes(&self.tabs[i].title) });
        true
    }

    /// Показать страницу `i`, скрыть прежнюю.
    fn show_page(&mut self, i: usize) {
        let old = self.tabs[self.active].page;
        let new = self.tabs[i].page;
        if let Some(v) = self.group.view_mut(old) {
            v.set_state(sf::VISIBLE, false);
        }
        if let Some(v) = self.group.view_mut(new) {
            v.set_state(sf::VISIBLE, true);
        }
        self.active = i;
    }

    /// Следующая (`step = 1`) или предыдущая (`-1`) разрешённая вкладка по кругу.
    fn neighbour(&self, step: i32) -> Option<usize> {
        let n = self.tabs.len() as i32;
        (1..n).map(|k| (self.active as i32 + step * k).rem_euclid(n) as usize).find(|&i| !self.tabs[i].disabled)
    }

    /// Ширина заголовка вкладки на экране: пробел + текст + пробел.
    fn tab_width(t: &Tab) -> i32 {
        cstr_width(&t.title) as i32 + 2
    }

    /// Начала заголовков (без учёта прокрутки): заголовок `i` занимает
    /// клетки `x[i] .. x[i] + ширина`, между заголовками — разделитель `│`.
    fn tab_positions(&self) -> Vec<i32> {
        let mut x = 1;
        self.tabs
            .iter()
            .map(|t| {
                let start = x;
                x += Self::tab_width(t) + 1;
                start
            })
            .collect()
    }

    /// Сдвиг строки заголовков влево, если все заголовки не помещаются:
    /// наименьший, при котором заголовок активной вкладки виден целиком.
    /// Считается заново при каждом рисовании — поэтому он сам следует и за
    /// сменой вкладки, и за изменением размера.
    fn header_scroll(&self) -> i32 {
        let Some(&x) = self.tab_positions().get(self.active) else { return 0 };
        let w = Self::tab_width(&self.tabs[self.active]);
        let width = self.group.vs.size.x;
        let mut s = 0;
        // Оставляем по клетке под стрелки «◄» и «►».
        if x - s < 1 {
            s = x - 1;
        }
        if x + w - s > width - 1 {
            s = x + w - (width - 1);
        }
        s.max(0)
    }

    /// Номер вкладки под точкой `x` строки заголовков (локальная координата).
    fn tab_at(&self, x: i32) -> Option<usize> {
        let s = self.header_scroll();
        self.tab_positions().iter().zip(&self.tabs).position(|(&start, t)| (start..start + Self::tab_width(t)).contains(&(x + s)))
    }

    /// Номер вкладки с горячей буквой `c`.
    fn tab_by_hotkey(&self, c: char) -> Option<usize> {
        self.tabs.iter().position(|t| !t.disabled && hotkey(&t.title).is_some_and(|h| same_hotkey(c, h)))
    }

    /// Tab внутри страницы: перейти к следующему элементу. Возвращает
    /// `false`, если текущий элемент — последний (первый для Shift+Tab):
    /// тогда клавиша уходит окну, и фокус переходит к элементу за вкладками.
    fn tab_inside_page(&mut self, forward: bool, ctx: &mut Ctx) -> bool {
        let page_id = self.tabs[self.active].page;
        let Some(page) = self.group.find::<Group>(page_id) else { return false };
        // Номера элементов страницы, которые могут получить фокус.
        let selectable: Vec<usize> = page
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let vs = c.vs();
                vs.is_visible() && vs.is_selectable() && !vs.is_disabled()
            })
            .map(|(i, _)| i)
            .collect();
        let at_edge = match (page.current, forward) {
            (Some(c), true) => selectable.last() == Some(&c),
            (Some(c), false) => selectable.first() == Some(&c),
            (None, _) => selectable.is_empty(),
        };
        if at_edge {
            return false;
        }
        // Через `call_on`, а не напрямую: так сообщения элементов страницы
        // (метки слушают `cm::RECEIVED_FOCUS`) обработаются с правильной
        // глубиной вложенности.
        self.group.call_on(page_id, ctx, &mut |v, ctx| {
            if let Some(g) = v.as_group_mut() {
                g.select_next(forward, ctx);
            }
        });
        true
    }

    /// Клавиши, общие для обеих фаз: Ctrl+PgUp/PgDn и Alt+буква.
    /// Возвращает `true`, если клавиша обработана.
    fn handle_switch_keys(&mut self, k: crate::event::KeyEvent, ctx: &mut Ctx) -> bool {
        let target = match k.key {
            Key::PgDn if k.mods == Mods::CTRL => self.neighbour(1),
            Key::PgUp if k.mods == Mods::CTRL => self.neighbour(-1),
            _ => k.alt_char().and_then(|c| self.tab_by_hotkey(c)),
        };
        let Some(i) = target else { return false };
        if self.select_tab(i, ctx) && !self.group.vs.is_selected() {
            // Вкладку выбрали, пока фокус был у соседа, — забираем фокус.
            ctx.select(self.id());
        }
        true
    }

    /// Мышь над строкой заголовков. `m.pos` — в координатах владельца.
    fn handle_header_mouse(&mut self, ev: &mut Event, m: MouseEvent, ctx: &mut Ctx) {
        let local = self.group.vs.make_local(m.pos);
        match ev {
            Event::MouseDown(_) => {
                let width = self.group.vs.size.x;
                let target = if local.x == 0 && self.header_scroll() > 0 {
                    // Стрелка «◄» — к предыдущей вкладке.
                    self.neighbour(-1)
                } else if local.x == width - 1 && self.overflows() {
                    self.neighbour(1)
                } else {
                    self.tab_at(local.x)
                };
                if let Some(i) = target {
                    self.select_tab(i, ctx);
                }
                if !self.group.vs.is_selected() {
                    ctx.select(self.id());
                }
                ev.clear();
            }
            Event::MouseWheel(_) => {
                if let Some(i) = self.neighbour(m.wheel as i32) {
                    self.select_tab(i, ctx);
                }
                ev.clear();
            }
            // Отпускание и движение над шапкой ничего не делают.
            _ => ev.clear(),
        }
    }

    /// Все заголовки не помещаются в ширину (справа есть скрытые).
    fn overflows(&self) -> bool {
        let Some((&x, t)) = self.tab_positions().last().zip(self.tabs.last()) else { return false };
        x + Self::tab_width(t) - self.header_scroll() > self.group.vs.size.x
    }
}

impl View for TabView {
    crate::impl_group_basics!(group);

    fn draw(&self, dc: &mut DrawCtx) {
        let size = self.group.vs.size;
        // Шапка и фон рисуются через свою палитру: тогда номера цветов
        // правильно переводятся и в диалоге, и в обычном окне.
        {
            let mut hdc = dc.sub(Rect::new(0, 0, size.x, size.y), TAB_VIEW_PALETTE);
            let focused = self.group.vs.state & (sf::FOCUSED | sf::ACTIVE) == sf::FOCUSED | sf::ACTIVE;
            let normal = hdc.color(1);
            let line = hdc.color(5);
            // Фон страницы: пустые места страница не закрашивает.
            hdc.fill(Rect::new(0, self.header.min(size.y), size.x, size.y), ' ', hdc.color(7));

            // Строка заголовков: собираем в буфер «как есть», потом сдвигаем.
            let positions = self.tab_positions();
            let total = positions.last().zip(self.tabs.last()).map(|(&x, t)| x + Self::tab_width(t) + 1).unwrap_or(1).max(size.x);
            let mut b = DrawBuffer::new(total as usize);
            b.move_char(0, ' ', normal, total as usize);
            for (i, (t, &x)) in self.tabs.iter().zip(&positions).enumerate() {
                let (lo, hi) = if t.disabled {
                    (6, 6)
                } else if i == self.active {
                    (if focused { 2 } else { 3 }, 4)
                } else {
                    (1, 4)
                };
                let attrs = hdc.get_color(lo as u16 | (hi as u16) << 8);
                let w = Self::tab_width(t) as usize;
                b.move_char(x as usize, ' ', crate::color::lo(attrs), w);
                b.move_cstr(x as usize + 1, &t.title, attrs);
                // Разделитель после заголовка.
                b.move_char(x as usize + w, '│', line, 1);
            }
            let s = self.header_scroll();
            hdc.write_cells(0, 0, &b.cells[s as usize..(s + size.x).min(total) as usize]);
            // Стрелки: слева и справа есть скрытые заголовки.
            if s > 0 {
                hdc.write_char(0, 0, '◄', line, 1);
            }
            if self.overflows() {
                hdc.write_char(size.x - 1, 0, '►', line, 1);
            }

            // Линия под заголовками: под активной вкладкой — двойная,
            // под разделителями — «┴».
            if self.header >= 2 && size.y >= 2 {
                hdc.write_char(0, 1, '─', line, size.x);
                for (i, (t, &x)) in self.tabs.iter().zip(&positions).enumerate() {
                    let w = Self::tab_width(t);
                    if i == self.active {
                        hdc.write_char(x - s, 1, '═', line, w);
                    }
                    let sep = x + w - s;
                    if (0..size.x).contains(&sep) {
                        hdc.write_char(sep, 1, boxdraw::glyph([1, 0, 1, 1]), line, 1);
                    }
                }
            }
        }
        // Страницы (видна только активная).
        self.group.draw_children(dc);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        // Фаза «после текущего»: фокус у соседа по диалогу. Здесь только
        // переключение вкладок — элементы страницы этого события не видят.
        if ctx.phase == Phase::PostProcess && !self.group.vs.is_selected() {
            if let Some(k) = ev.key() {
                if self.handle_switch_keys(k, ctx) {
                    ev.clear();
                }
            }
            return;
        }
        // Повторная доставка в фазе PostProcess самим вкладкам (они и
        // текущие, и с `of::POST_PROCESS`): событие уже было у страницы.
        if ctx.phase == Phase::PostProcess {
            return;
        }

        // Мышь над шапкой — наша.
        if let Some(&m) = ev.mouse() {
            let local = self.group.vs.make_local(m.pos);
            if local.y >= 0 && local.y < self.header && !ctx.mouse_grabbed_by(self.id()) && ctx.mouse_grab.is_none() {
                self.handle_header_mouse(ev, m, ctx);
                return;
            }
        }

        // Ctrl+PgUp/PgDn — раньше страницы: переключение вкладок важнее
        // (иначе многострочный редактор на странице забрал бы эти клавиши).
        if let Some(k) = ev.key() {
            if matches!(k.key, Key::PgUp | Key::PgDn) && k.mods == Mods::CTRL && self.handle_switch_keys(k, ctx) {
                ev.clear();
                return;
            }
        }

        // Всё остальное — странице (через группу: она переведёт координаты
        // мыши и разошлёт широковещательные сообщения всем страницам).
        self.group.handle_group_event(ev, ctx);
        if ev.is_nothing() {
            return;
        }

        // То, что страница не взяла: Tab внутри страницы и Alt+буква.
        if let Some(k) = ev.key() {
            if (k.key == Key::Tab || k.key == Key::BackTab) && !k.mods.ctrl && !k.mods.alt {
                let forward = !(k.mods.shift || k.key == Key::BackTab);
                if self.tab_inside_page(forward, ctx) {
                    ev.clear();
                }
            } else if self.handle_switch_keys(k, ctx) {
                ev.clear();
            }
        }
    }

    fn set_state(&mut self, flag: u16, enable: bool) {
        self.group.set_group_state(flag, enable);
    }

    fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
        self.group.valid(command, ctx)
    }

    /// Вкладки занимают всё свободное место раскладки.
    fn size_policy(&self) -> SizePolicy {
        SizePolicy::new(Policy::Expanding, Policy::Expanding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{KeyEvent, MB_LEFT};
    use crate::platform::HeadlessBackend;
    use crate::widgets::{Button, Dialog, InputLine, StaticText};
    use crate::Program;

    /// Диалог с тремя вкладками (на второй — две строки ввода), кнопкой OK
    /// и программа с ним. Возвращает программу, id диалога и id вкладок.
    fn setup() -> (Program, ViewId, ViewId) {
        let mut app = Program::new(Box::new(HeadlessBackend::new(60, 20)), None, None);
        let mut d = Dialog::new(Rect::new(0, 0, 40, 12), "Т");
        let mut tabs = TabView::new(Rect::new(1, 1, 39, 8));
        let a = tabs.add_tab("~О~бщие");
        tabs.page_mut(a).add(StaticText::new(Rect::new(1, 0, 20, 1), "первая"));
        let b = tabs.add_tab("~Р~едактор");
        tabs.page_mut(b).add(InputLine::new(Rect::new(1, 0, 20, 1), 30));
        tabs.page_mut(b).add(InputLine::new(Rect::new(1, 2, 20, 3), 30));
        let c = tabs.add_tab("~Ц~вета");
        tabs.page_mut(c).add(StaticText::new(Rect::new(1, 0, 20, 1), "третья"));
        let tid = d.add(tabs);
        d.add(Button::new(Rect::new(14, 9, 24, 11), "O~K~", cm::OK, crate::widgets::bf::DEFAULT));
        d.select(tid);
        let did = app.insert_window(d);
        (app, did, tid)
    }

    fn key(app: &mut Program, k: Key, m: Mods) {
        app.handle(Event::KeyDown(KeyEvent::new(k, m)), None);
    }

    fn active(app: &Program, tid: ViewId) -> usize {
        app.find::<TabView>(tid).unwrap().active()
    }

    #[test]
    fn header_and_pages_draw() {
        let (mut app, _, _) = setup();
        app.redraw();
        let s = app.screen_text();
        assert!(s.contains(" Общие │ Редактор │ Цвета │"), "{s}");
        assert!(s.contains("═══════┴──────────┴───────┴"), "{s}");
        assert!(s.contains("первая") && !s.contains("третья"), "{s}");
    }

    #[test]
    fn ctrl_pgdn_alt_letter_and_wrap() {
        let (mut app, _, tid) = setup();
        key(&mut app, Key::PgDn, Mods::CTRL);
        assert_eq!(active(&app, tid), 1);
        key(&mut app, Key::Char('ц'), Mods::ALT);
        assert_eq!(active(&app, tid), 2);
        // По кругу: после последней — первая.
        key(&mut app, Key::PgDn, Mods::CTRL);
        assert_eq!(active(&app, tid), 0);
        key(&mut app, Key::PgUp, Mods::CTRL);
        assert_eq!(active(&app, tid), 2);
        app.redraw();
        assert!(app.screen_text().contains("третья"));
    }

    #[test]
    fn disabled_tab_is_skipped() {
        let (mut app, _, tid) = setup();
        app.find_mut::<TabView>(tid).unwrap().set_tab_disabled(1, true);
        key(&mut app, Key::PgDn, Mods::CTRL);
        assert_eq!(active(&app, tid), 2);
        key(&mut app, Key::Char('р'), Mods::ALT);
        assert_eq!(active(&app, tid), 2);
    }

    #[test]
    fn typing_goes_to_page_and_tab_leaves_at_edge() {
        let (mut app, _, tid) = setup();
        key(&mut app, Key::PgDn, Mods::CTRL);
        for c in "аб".chars() {
            key(&mut app, Key::Char(c), Mods::NONE);
        }
        // Tab: со второй строки ввода — ещё внутри страницы.
        key(&mut app, Key::Tab, Mods::NONE);
        key(&mut app, Key::Char('в'), Mods::NONE);
        let data = app.find::<TabView>(tid).unwrap().get_data();
        let pages = data.as_list().unwrap();
        // Страница 1 (первая) без данных, у второй — две строки.
        assert_eq!(pages[0].as_list().unwrap()[0].as_str(), Some("аб"));
        assert_eq!(pages[0].as_list().unwrap()[1].as_str(), Some("в"));
        // Ещё Tab — последний элемент страницы: фокус уходит к кнопке.
        key(&mut app, Key::Tab, Mods::NONE);
        assert!(!app.find::<TabView>(tid).unwrap().vs().is_selected());
        // Ctrl+PgDn работает и с кнопки, и возвращает фокус вкладкам.
        key(&mut app, Key::PgDn, Mods::CTRL);
        assert_eq!(active(&app, tid), 2);
        assert!(app.find::<TabView>(tid).unwrap().vs().is_selected());
    }

    #[test]
    fn click_on_header() {
        let (mut app, _, tid) = setup();
        app.redraw();
        // Где на экране заголовок «Цвета»?
        let s = app.screen_text();
        let row = s.lines().position(|l| l.contains("Цвета")).unwrap();
        let col = s.lines().nth(row).unwrap().chars().position(|c| c == 'Ц').unwrap() as i32;
        click(&mut app, Point::new(col, row as i32));
        assert_eq!(active(&app, tid), 2);
    }

    /// Щелчок в точке экрана через обычный путь событий программы.
    fn click(app: &mut Program, pos: Point) {
        let m = MouseEvent { pos, buttons: MB_LEFT, ..Default::default() };
        app.handle(Event::MouseDown(m), None);
        app.handle(Event::MouseUp(MouseEvent { buttons: 0, ..m }), None);
    }

    #[test]
    fn narrow_header_scrolls_to_active() {
        let mut tabs = TabView::new(Rect::new(1, 1, 15, 6));
        for t in ["Один", "Два", "Три", "Четыре"] {
            tabs.add_tab(t);
        }
        tabs.set_active(3);
        // Активный заголовок «Четыре» виден целиком, слева — стрелка.
        let mut app = Program::new(Box::new(HeadlessBackend::new(20, 8)), None, None);
        let mut w = crate::widgets::Window::new(Rect::new(0, 0, 18, 7), "", 0);
        w.flags = 0;
        w.add(tabs);
        app.insert_window(w);
        app.redraw();
        let row = app.screen().line_text(1);
        assert!(row.contains("◄") && row.contains("Четыре"), "{row}");
    }
}
