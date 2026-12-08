//! Даты: [`Date`] (календарная арифметика без внешних библиотек),
//! [`Calendar`] (сетка месяца) и [`DatePicker`] (поле даты с выпадающим
//! календарём).
//!
//! ```text
//!  [03.12.2026     ▼]      ╔═══════════════════════╗
//!                          ║ ‹   Декабрь 2026    › ║
//!                          ║ Пн Вт Ср Чт Пт Сб Вс  ║
//!                          ║     1  2 [3] 4  5  6  ║
//!                          ║  7  8  9 10 11 12 13  ║
//!                          ╚═══════════════════════╝
//! ```
//!
//! Неделя начинается с понедельника. Названия месяцев и дней недели —
//! на языке надписей библиотеки ([`crate::locale`]).
//!
//! При смене даты владельцу рассылается [`cm::DATE_CHANGED`] с
//! `Info::Text { id, text }`: id календаря или поля и дата в виде
//! `ГГГГ-ММ-ДД`. Данные (`get_data`/`set_data`) — та же строка.

use std::fmt;

use crate::drawbuf::DrawBuffer;
use crate::event::{cm, Event, Info, Key, Mods};
use crate::geometry::{Point, Rect};
use crate::locale::{language, Language};
use crate::text::str_width;
use crate::view::{default_handle_event, of, sf, Ctx, DrawCtx, Value, View, ViewId, ViewState};
use crate::widgets::Dialog;

// ----------------------------------------------------------------------
// Date
// ----------------------------------------------------------------------

/// Календарная дата (григорианский календарь).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    /// 1–12.
    pub month: u32,
    /// 1–31.
    pub day: u32,
}

/// Как показывать дату.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DateFormat {
    /// `03.12.2026` — принято в России и Европе.
    #[default]
    Dmy,
    /// `2026-12-03` — ISO 8601.
    Iso,
    /// `12/03/2026` — американский.
    Mdy,
}

/// Високосный год?
pub fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Дней в месяце.
pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(y) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    /// Дата, если такая существует (`Date::new(2026, 2, 30)` — `None`).
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        if (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month) {
            Some(Date { year, month, day })
        } else {
            None
        }
    }

    /// Сегодня (по местному времени).
    pub fn today() -> Date {
        let t = crate::platform::time::now();
        Date { year: t.year as i32, month: t.month, day: t.day }
    }

    /// Номер дня от 1 января 1970 года (алгоритм Говарда Хиннанта).
    pub fn to_days(self) -> i64 {
        let y = self.year as i64 - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    /// Дата по номеру дня от 1 января 1970 года.
    pub fn from_days(days: i64) -> Date {
        let t = crate::platform::time::utc_from_secs(days * 86400);
        Date { year: t.year as i32, month: t.month, day: t.day }
    }

    /// День недели: 0 — понедельник … 6 — воскресенье.
    pub fn weekday(self) -> u32 {
        // 1 января 1970 года — четверг (3).
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    /// Суббота или воскресенье?
    pub fn is_weekend(self) -> bool {
        self.weekday() >= 5
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    /// Сдвиг на `n` месяцев; 31 января + 1 месяц = 28 (29) февраля.
    pub fn add_months(self, n: i32) -> Date {
        let total = self.year * 12 + (self.month as i32 - 1) + n;
        let (year, month) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
        Date { year, month, day: self.day.min(days_in_month(year, month)) }
    }

    pub fn add_years(self, n: i32) -> Date {
        self.add_months(n * 12)
    }

    /// Первое число месяца.
    pub fn first_of_month(self) -> Date {
        Date { day: 1, ..self }
    }

    /// Последнее число месяца.
    pub fn last_of_month(self) -> Date {
        Date { day: days_in_month(self.year, self.month), ..self }
    }

    /// Строка в нужном формате.
    pub fn format(self, f: DateFormat) -> String {
        match f {
            DateFormat::Dmy => format!("{:02}.{:02}.{:04}", self.day, self.month, self.year),
            DateFormat::Iso => format!("{:04}-{:02}-{:02}", self.year, self.month, self.day),
            DateFormat::Mdy => format!("{:02}/{:02}/{:04}", self.month, self.day, self.year),
        }
    }

    /// Разбор даты: `ГГГГ-ММ-ДД`, `ДД.ММ.ГГГГ` или `ММ/ДД/ГГГГ`.
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let nums = |sep: char| -> Option<Vec<i64>> {
            let v: Vec<_> = s.split(sep).map(|p| p.trim().parse::<i64>().ok()).collect::<Option<_>>()?;
            (v.len() == 3).then_some(v)
        };
        let (y, m, d) = if let Some(v) = nums('-') {
            (v[0], v[1], v[2])
        } else if let Some(v) = nums('.') {
            (v[2], v[1], v[0])
        } else {
            let v = nums('/')?;
            (v[2], v[0], v[1])
        };
        Date::new(i32::try_from(y).ok()?, u32::try_from(m).ok()?, u32::try_from(d).ok()?)
    }
}

impl fmt::Display for Date {
    /// ISO 8601: `2026-12-03`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format(DateFormat::Iso))
    }
}

/// Название месяца (1–12) на языке надписей.
pub fn month_name(m: u32) -> &'static str {
    const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const RU: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
    let i = (m.clamp(1, 12) - 1) as usize;
    match language() {
        Language::Ru => RU[i],
        Language::En => EN[i],
    }
}

/// Дата, подрезанная под необязательные границы (Calendar и DatePicker).
fn clamp_date(d: Date, min: Option<Date>, max: Option<Date>) -> Date {
    let d = min.map_or(d, |m| d.max(m));
    max.map_or(d, |m| d.min(m))
}

/// Сообщить `cm::DATE_CHANGED`, если дата изменилась.
fn notify_date_change(old: Date, new: Date, id: ViewId, ctx: &mut Ctx) {
    if new != old {
        ctx.message(cm::DATE_CHANGED, Info::Text { id, text: new.to_string() });
    }
}

/// Короткие названия дней недели, начиная с понедельника.
pub fn weekday_names() -> [&'static str; 7] {
    match language() {
        Language::Ru => ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
        Language::En => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    }
}

// ----------------------------------------------------------------------
// Calendar
// ----------------------------------------------------------------------

/// Палитра календаря (индексы палитры диалога): 1 — числа, 2 — заголовок
/// и дни недели, 3 — выбранное число, 4 — сегодня, 5 — выходные.
pub const CALENDAR_PALETTE: &[u8] = b"\x06\x07\x14\x08\x09";

/// Размер календаря: 21 × 8 клеток.
pub const CALENDAR_SIZE: Point = Point { x: 21, y: 8 };

/// Сетка месяца: заголовок `‹ Декабрь 2026 ›`, дни недели и 6 недель.
///
/// Клавиши: ← → — день, ↑ ↓ — неделя, PgUp / PgDn — месяц,
/// Ctrl+PgUp / Ctrl+PgDn — год, Home / End — начало и конец месяца,
/// `T` — сегодня. Мышь: щелчок по числу, по `‹` `›`, колесо — месяцы.
pub struct Calendar {
    pub vs: ViewState,
    date: Date,
    /// «Сегодня» (выделяется цветом); задаётся при создании.
    pub today: Date,
    /// Наименьшая и наибольшая допустимые даты.
    pub min: Option<Date>,
    pub max: Option<Date>,
}

impl Calendar {
    /// Календарь 21 × 8 с левым верхним углом `at`.
    pub fn new(at: Point, date: Date) -> Self {
        let mut vs = ViewState::new(Rect::new(at.x, at.y, at.x + CALENDAR_SIZE.x, at.y + CALENDAR_SIZE.y));
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        Calendar { vs, date, today: Date::today(), min: None, max: None }
    }

    pub fn date(&self) -> Date {
        self.date
    }

    /// Выбрать дату без сообщения (подрезается под `min`/`max`).
    pub fn set_date(&mut self, d: Date) {
        self.date = clamp_date(d, self.min, self.max);
    }

    fn change(&mut self, d: Date, ctx: &mut Ctx) {
        let old = self.date;
        self.set_date(d);
        notify_date_change(old, self.date, self.vs.id, ctx);
    }

    /// Дата в клетке сетки `(col, row)` (row 0 — первая неделя) или `None`,
    /// если клетка вне месяца.
    fn date_at(&self, col: i32, row: i32) -> Option<Date> {
        let first = self.date.first_of_month();
        let n = row * 7 + col - first.weekday() as i32 + 1;
        if (0..7).contains(&col) && n >= 1 && n as u32 <= days_in_month(first.year, first.month) {
            Some(Date { day: n as u32, ..first })
        } else {
            None
        }
    }

    /// Текст сетки без цветов (для тестов).
    pub fn render_text(&self) -> Vec<String> {
        let mut out = Vec::new();
        let title = format!("{} {}", month_name(self.date.month), self.date.year);
        let w = CALENDAR_SIZE.x as usize;
        let pad = w.saturating_sub(str_width(&title) + 2) / 2;
        let mut head = format!("‹{}{}", " ".repeat(pad), title);
        head.push_str(&" ".repeat(w - 1 - str_width(&head)));
        head.push('›');
        out.push(head);
        out.push(weekday_names().join(" "));
        for row in 0..6 {
            let mut line = String::new();
            for col in 0..7 {
                match self.date_at(col, row) {
                    Some(d) => line.push_str(&format!("{:>2}", d.day)),
                    None => line.push_str("  "),
                }
                if col < 6 {
                    line.push(' ');
                }
            }
            out.push(line);
        }
        out
    }
}

impl View for Calendar {
    fn size_hint(&self) -> Option<Point> {
        Some(CALENDAR_SIZE)
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let (normal, head, sel, today, weekend) = (dc.color(1), dc.color(2), dc.color(3), dc.color(4), dc.color(5));
        let w = self.vs.size.x.max(0) as usize;
        let lines = self.render_text();
        for y in 0..self.vs.size.y {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', normal, w);
            if let Some(l) = lines.get(y as usize) {
                b.move_str_limited(0, l, if y < 2 { head } else { normal }, w);
                if y >= 2 {
                    for col in 0..7 {
                        if let Some(d) = self.date_at(col, y - 2) {
                            let attr = if d == self.date {
                                sel
                            } else if d == self.today {
                                today
                            } else if d.is_weekend() {
                                weekend
                            } else {
                                normal
                            };
                            b.move_str((col * 3) as usize, &format!("{:>2}", d.day), attr);
                        }
                    }
                }
            }
            dc.write_line(0, y, self.vs.size.x, 1, &b);
        }
        // Курсор — на выбранном числе (для экранных дикторов и терминалов).
    }

    fn palette(&self) -> &'static [u8] {
        CALENDAR_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let d = self.date;
        match ev {
            Event::MouseDown(m) => {
                let p = self.vs.make_local(m.pos);
                if p.y == 0 && p.x <= 1 {
                    self.change(d.add_months(-1), ctx);
                } else if p.y == 0 && p.x >= self.vs.size.x - 2 {
                    self.change(d.add_months(1), ctx);
                } else if p.y >= 2 {
                    if let Some(nd) = self.date_at(p.x / 3, p.y - 2) {
                        self.change(nd, ctx);
                    }
                }
                // Двойной щелчок по числу не гасим: его увидит окно календаря.
                if !m.double {
                    ev.clear();
                }
            }
            Event::MouseWheel(m) => {
                self.change(d.add_months(-(m.wheel.signum() as i32)), ctx);
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() => {
                let nd = match (k.key, k.mods) {
                    (Key::Left, Mods::NONE) => d.add_days(-1),
                    (Key::Right, Mods::NONE) => d.add_days(1),
                    (Key::Up, Mods::NONE) => d.add_days(-7),
                    (Key::Down, Mods::NONE) => d.add_days(7),
                    (Key::PgUp, Mods::NONE) => d.add_months(-1),
                    (Key::PgDn, Mods::NONE) => d.add_months(1),
                    (Key::PgUp, Mods::CTRL) => d.add_years(-1),
                    (Key::PgDn, Mods::CTRL) => d.add_years(1),
                    (Key::Home, Mods::NONE) => d.first_of_month(),
                    (Key::End, Mods::NONE) => d.last_of_month(),
                    (Key::Char('t' | 'T' | 'е' | 'Е'), Mods::NONE) => self.today,
                    _ => return,
                };
                self.change(nd, ctx);
                ev.clear();
            }
            _ => {}
        }
    }

    fn has_data(&self) -> bool {
        true
    }

    fn get_data(&self) -> Value {
        Value::Str(self.date.to_string())
    }

    fn set_data(&mut self, value: &Value) {
        if let Some(d) = value.as_str().and_then(Date::parse) {
            self.set_date(d);
        }
    }
}

// ----------------------------------------------------------------------
// CalendarPopup
// ----------------------------------------------------------------------

/// Выпадающее окно с календарём (его открывает [`DatePicker`]): Enter или
/// двойной щелчок по числу — выбрать, Esc — отмена.
pub struct CalendarPopup {
    pub dlg: Dialog,
    cal: ViewId,
}

impl CalendarPopup {
    /// Окно 23 × 10 (календарь в рамке) в точке `at`.
    pub fn new(at: Point, date: Date, min: Option<Date>, max: Option<Date>) -> Self {
        let mut dlg = Dialog::new(Rect::new(at.x, at.y, at.x + CALENDAR_SIZE.x + 2, at.y + CALENDAR_SIZE.y + 2), "");
        dlg.win.flags = 0;
        let mut c = Calendar::new(Point::new(1, 1), date);
        c.min = min;
        c.max = max;
        let cal = dlg.add(c);
        CalendarPopup { dlg, cal }
    }

    /// Выбранная дата.
    pub fn date(&self) -> Date {
        self.dlg.win.group.find::<Calendar>(self.cal).map(|c| c.date()).unwrap_or_else(Date::today)
    }
}

impl View for CalendarPopup {
    crate::impl_group_basics!(dlg.win.group);

    fn as_window(&self) -> Option<&crate::widgets::Window> {
        Some(&self.dlg.win)
    }
    fn as_window_mut(&mut self) -> Option<&mut crate::widgets::Window> {
        Some(&mut self.dlg.win)
    }
    fn draw(&self, dc: &mut DrawCtx) {
        self.dlg.draw(dc);
    }
    fn palette(&self) -> &'static [u8] {
        self.dlg.palette()
    }
    fn set_state(&mut self, flag: u16, enable: bool) {
        self.dlg.set_state(flag, enable);
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        let modal = self.dlg.win.group.vs.state & sf::MODAL != 0;
        if let Event::KeyDown(k) = ev {
            if modal && k.key == Key::Enter && k.mods == Mods::NONE {
                ctx.end_modal(cm::OK);
                ev.clear();
                return;
            }
        }
        let double = matches!(ev, Event::MouseDown(m) if m.double);
        self.dlg.handle_event(ev, ctx);
        if double && modal {
            ctx.end_modal(cm::OK);
        }
    }
}

// ----------------------------------------------------------------------
// DatePicker
// ----------------------------------------------------------------------

/// Палитра поля даты — как у строки ввода: 1 — обычное, 2 — в фокусе,
/// 3 — выделение, 4 — стрелка `▼`.
pub const DATE_PICKER_PALETTE: &[u8] = b"\x13\x13\x14\x15";

/// Поле даты с кнопкой `▼`: показывает дату, а календарь открывается
/// клавишей ↓ (Alt+↓, F4, пробел) или щелчком мыши.
///
/// Прямо в поле: `+` / `-` — день вперёд или назад, PgUp / PgDn — месяц,
/// `T` — сегодня. Высота — одна строка, ширина — от 13 клеток.
pub struct DatePicker {
    pub vs: ViewState,
    date: Date,
    pub format: DateFormat,
    pub min: Option<Date>,
    pub max: Option<Date>,
}

impl DatePicker {
    pub fn new(bounds: Rect, date: Date) -> Self {
        let mut vs = ViewState::new(bounds);
        vs.options |= of::SELECTABLE | of::FIRST_CLICK;
        DatePicker { vs, date, format: DateFormat::Dmy, min: None, max: None }
    }

    pub fn with_format(mut self, f: DateFormat) -> Self {
        self.format = f;
        self
    }

    /// Допустимый диапазон дат.
    pub fn with_range(mut self, min: Date, max: Date) -> Self {
        self.min = Some(min);
        self.max = Some(max.max(min));
        self.date = self.date.clamp(min, max.max(min));
        self
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn set_date(&mut self, d: Date) {
        self.date = clamp_date(d, self.min, self.max);
    }

    fn change(&mut self, d: Date, ctx: &mut Ctx) {
        let old = self.date;
        self.set_date(d);
        notify_date_change(old, self.date, self.vs.id, ctx);
    }

    /// Открыть календарь под полем (или над ним, если снизу нет места).
    fn popup(&mut self, ctx: &mut Ctx) {
        let me = self.vs.id;
        let w = Box::new(CalendarPopup::new(Point::new(0, 0), self.date, self.min, self.max));
        let (pw, ph) = (CALENDAR_SIZE.x + 2, CALENDAR_SIZE.y + 2);
        let place = Box::new(move |r: Rect, owner: Point| {
            // Правый край календаря — у правого края поля.
            let x = (r.b.x - pw).clamp(0, (owner.x - pw).max(0));
            let y = if r.b.y + ph <= owner.y { r.b.y } else { (r.a.y - ph).max(0) };
            Rect::new(x, y, x + pw, y + ph)
        });
        ctx.exec_placed(w, Some(me), 0, me, place);
    }
}

impl View for DatePicker {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(14, 1))
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let color = if self.vs.is_focused() { dc.color(2) } else { dc.color(1) };
        let w = self.vs.size.x.max(0) as usize;
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', color, w);
        b.move_str_limited(1, &self.date.format(self.format), color, w.saturating_sub(3));
        if w >= 2 {
            b.move_char(w - 1, '▼', dc.color(4), 1);
        }
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        DATE_PICKER_PALETTE
    }

    fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
        default_handle_event(&self.vs, ev, ctx);
        let d = self.date;
        match ev {
            Event::MouseDown(_) => {
                self.popup(ctx);
                ev.clear();
            }
            Event::KeyDown(k) if self.vs.is_focused() => {
                match (k.key, k.mods) {
                    (Key::Down, Mods::NONE) | (Key::Down, Mods::ALT) | (Key::F(4), Mods::NONE) | (Key::Char(' '), Mods::NONE) => self.popup(ctx),
                    (Key::Char('+'), _) => self.change(d.add_days(1), ctx),
                    (Key::Char('-'), _) => self.change(d.add_days(-1), ctx),
                    (Key::PgUp, Mods::NONE) => self.change(d.add_months(-1), ctx),
                    (Key::PgDn, Mods::NONE) => self.change(d.add_months(1), ctx),
                    (Key::Char('t' | 'T' | 'е' | 'Е'), Mods::NONE) => self.change(Date::today(), ctx),
                    _ => return,
                }
                ev.clear();
            }
            _ => {}
        }
    }

    /// Календарь закрыт: выбранная дата — в поле.
    fn exec_result(&mut self, _tag: u16, command: u16, view: Box<dyn View>, ctx: &mut Ctx) {
        if command != cm::OK {
            return;
        }
        if let Ok(p) = view.into_any().downcast::<CalendarPopup>() {
            self.change(p.date(), ctx);
        }
    }

    fn has_data(&self) -> bool {
        true
    }

    /// Данные — дата `ГГГГ-ММ-ДД`.
    fn get_data(&self) -> Value {
        Value::Str(self.date.to_string())
    }

    fn set_data(&mut self, value: &Value) {
        if let Some(d) = value.as_str().and_then(Date::parse) {
            self.set_date(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::KeyEvent;

    fn d(y: i32, m: u32, day: u32) -> Date {
        Date::new(y, m, day).unwrap()
    }

    #[test]
    fn date_math() {
        assert_eq!(Date::new(2026, 2, 29), None);
        assert_eq!(Date::new(2024, 2, 29), Some(d(2024, 2, 29)));
        assert_eq!(d(1970, 1, 1).to_days(), 0);
        assert_eq!(Date::from_days(0), d(1970, 1, 1));
        assert_eq!(Date::from_days(d(2026, 12, 3).to_days()), d(2026, 12, 3));
        assert_eq!(d(2026, 12, 3).weekday(), 3, "3 декабря 2026 — четверг");
        assert_eq!(d(2000, 1, 1).weekday(), 5, "суббота");
        assert_eq!(d(2026, 12, 31).add_days(1), d(2027, 1, 1));
        assert_eq!(d(2026, 1, 31).add_months(1), d(2026, 2, 28));
        assert_eq!(d(2024, 2, 29).add_years(1), d(2025, 2, 28));
        assert_eq!(d(2026, 3, 15).add_months(-3), d(2025, 12, 15));
        assert_eq!(d(2026, 12, 3).format(DateFormat::Dmy), "03.12.2026");
        assert_eq!(d(2026, 12, 3).to_string(), "2026-12-03");
        assert_eq!(Date::parse("03.12.2026"), Some(d(2026, 12, 3)));
        assert_eq!(Date::parse("2026-12-03"), Some(d(2026, 12, 3)));
        assert_eq!(Date::parse("12/03/2026"), Some(d(2026, 12, 3)));
        assert_eq!(Date::parse("32.01.2026"), None);
    }

    #[test]
    fn calendar_grid_and_keys() {
        crate::locale::set_language(Language::En);
        let mut c = Calendar::new(Point::new(0, 0), d(2026, 12, 3));
        let t = c.render_text();
        assert_eq!(t[0], "‹   December 2026   ›");
        assert_eq!(t[1], "Mo Tu We Th Fr Sa Su");
        // 1 декабря 2026 — вторник.
        assert_eq!(t[2], "    1  2  3  4  5  6");
        assert_eq!(t[6], "28 29 30 31         ");
        let mut ctx = Ctx::new();
        c.vs.state |= sf::SELECTED | sf::FOCUSED;
        let mut key = |c: &mut Calendar, k: Key, m: Mods| c.handle_event(&mut Event::KeyDown(KeyEvent::new(k, m)), &mut ctx);
        key(&mut c, Key::Down, Mods::NONE);
        assert_eq!(c.date(), d(2026, 12, 10));
        key(&mut c, Key::PgDn, Mods::NONE);
        assert_eq!(c.date(), d(2027, 1, 10));
        key(&mut c, Key::End, Mods::NONE);
        assert_eq!(c.date(), d(2027, 1, 31));
        key(&mut c, Key::PgUp, Mods::CTRL);
        assert_eq!(c.date(), d(2026, 1, 31));
        c.max = Some(d(2026, 2, 1));
        key(&mut c, Key::Down, Mods::NONE);
        assert_eq!(c.date(), d(2026, 2, 1), "не дальше max");
        assert_eq!(c.date_at(0, 0), None);
        assert_eq!(c.date_at(6, 0), Some(d(2026, 2, 1)), "1 февраля 2026 — воскресенье");
    }
}
