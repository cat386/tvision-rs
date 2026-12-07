//! Время суток и длительность с точностью до секунды; без часовых поясов.

use crate::widgets::validate::Validator;
use crate::{cm, Ctx, DrawCtx, Event, Info, InputLine, Key, Point, Rect, Value, View};
use std::{fmt, str::FromStr, time::Duration};

/// Валидированное время суток: 00:00:00..=23:59:59 (без leap seconds).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeOfDay(u32);
impl TimeOfDay {
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self(hour as u32 * 3600 + minute as u32 * 60 + second as u32))
    }
    pub fn hour(self) -> u8 {
        (self.0 / 3600) as u8
    }
    pub fn minute(self) -> u8 {
        (self.0 / 60 % 60) as u8
    }
    pub fn second(self) -> u8 {
        (self.0 % 60) as u8
    }
    pub fn seconds_since_midnight(self) -> u32 {
        self.0
    }
}
impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour(), self.minute(), self.second())
    }
}
impl FromStr for TimeOfDay {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let n = parse_duration(s).ok_or("Нужно время ЧЧ:ММ:СС")?.as_secs();
        if n < 86400 {
            Ok(Self(n as u32))
        } else {
            Err("Время должно быть от 00:00:00 до 23:59:59")
        }
    }
}

/// Длительность ЧЧ:ММ:СС; часы могут превышать 23. Переполнение — None.
pub fn parse_duration(s: &str) -> Option<Duration> {
    let mut parts = s.split(':');
    let (h, m, sec) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || h.is_empty() || m.len() != 2 || sec.len() != 2 || ![h, m, sec].iter().all(|p| p.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let (h, m, sec): (u64, u64, u64) = (h.parse().ok()?, m.parse().ok()?, sec.parse().ok()?);
    if m >= 60 || sec >= 60 {
        return None;
    }
    Some(Duration::from_secs(h.checked_mul(3600)?.checked_add(m * 60)?.checked_add(sec)?))
}

/// ЧЧ:ММ:СС; дробная часть секунды не отображается.
pub fn format_duration(value: Duration) -> String {
    let n = value.as_secs();
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}

struct ClockValidator {
    min: u64,
    max: u64,
}
impl Validator for ClockValidator {
    fn is_valid_input(&self, s: &mut String, _: bool) -> bool {
        s.bytes().all(|c| c.is_ascii_digit() || c == b':') && s.bytes().filter(|&c| c == b':').count() <= 2
    }
    fn is_valid(&self, s: &str) -> bool {
        parse_duration(s).is_some_and(|d| (self.min..=self.max).contains(&d.as_secs()))
    }
    fn error_message(&self) -> String {
        format!("Нужно ЧЧ:ММ:СС от {} до {}.", format_duration(Duration::from_secs(self.min)), format_duration(Duration::from_secs(self.max)))
    }
}

fn input(bounds: Rect, value: u64, max_len: usize, min: u64, max: u64) -> InputLine {
    let mut il = InputLine::new(bounds, max_len).with_validator(ClockValidator { min, max });
    il.set_text(&format_duration(Duration::from_secs(value)));
    il.select_all(false);
    il
}

/// Поле времени суток. ↑/↓ и колесо меняют часть под курсором;
/// правая пара ▴▾ — кнопки. Переход через полночь циклический.
pub struct TimePicker {
    pub il: InputLine,
}
impl TimePicker {
    pub fn new(bounds: Rect, value: TimeOfDay) -> Self {
        Self { il: input(bounds, value.0 as u64, 8, 0, 86399) }
    }
    /// None означает незавершённый или некорректный ручной ввод.
    pub fn time(&self) -> Option<TimeOfDay> {
        self.il.text().parse().ok()
    }
    pub fn set_time(&mut self, value: TimeOfDay) {
        self.il.set_text(&value.to_string());
        self.il.select_all(false);
    }
    fn limits(&self) -> (u64, u64) {
        (0, 86399)
    }
}

/// Неотрицательная длительность, точность — секунда. В отличие от TimePicker
/// часы не ограничены 23, а изменение на границе диапазона останавливается.
pub struct DurationEdit {
    pub il: InputLine,
    min: u64,
    max: u64,
}
impl DurationEdit {
    pub fn new(bounds: Rect, value: Duration) -> Self {
        Self { il: input(bounds, value.as_secs(), 22, 0, u64::MAX), min: 0, max: u64::MAX }
    }
    pub fn with_range(mut self, min: Duration, max: Duration) -> Self {
        let value = parse_duration(&self.il.text()).unwrap_or_default();
        self.min = min.as_secs();
        self.max = max.as_secs().max(self.min);
        self.il.validator = Some(Box::new(ClockValidator { min: self.min, max: self.max }));
        self.set_duration(value);
        self
    }
    /// None означает незавершённый ввод или значение за пределами диапазона.
    pub fn duration(&self) -> Option<Duration> {
        parse_duration(&self.il.text()).filter(|d| (self.min..=self.max).contains(&d.as_secs()))
    }
    pub fn set_duration(&mut self, value: Duration) {
        self.il.set_text(&format_duration(Duration::from_secs(value.as_secs().clamp(self.min, self.max))));
        self.il.select_all(false);
    }
    fn limits(&self) -> (u64, u64) {
        (self.min, self.max)
    }
}

fn handle_clock(il: &mut InputLine, limits: (u64, u64), wrap: bool, command: u16, ev: &mut Event, ctx: &mut Ctx) {
    if il.vs.state & crate::sf::DISABLED != 0 {
        return;
    }
    let before = parse_duration(&il.text());
    let mut delta = None;
    match ev {
        Event::KeyDown(k) if il.vs.is_focused() && !k.mods.ctrl && !k.mods.alt => {
            if matches!(k.key, Key::Tab | Key::BackTab) && !il.valid(cm::OK, ctx) {
                ev.clear();
                return;
            }
            delta = match k.key {
                Key::Up => Some(1),
                Key::Down => Some(-1),
                Key::PgUp => Some(10),
                Key::PgDn => Some(-10),
                _ => None,
            };
        }
        Event::MouseWheel(m) if il.vs.is_focused() => delta = Some(-(m.wheel as i64)),
        Event::MouseDown(m) if m.buttons & 1 != 0 && il.vs.size.x >= 4 => {
            let x = il.vs.make_local(m.pos).x;
            if x >= il.vs.size.x - 2 {
                ctx.select(il.vs.id);
                delta = Some(if x == il.vs.size.x - 2 { 1 } else { -1 });
            }
        }
        _ => {}
    }
    if let Some(delta) = delta {
        let text = il.text();
        let cursor = il.cursor_pos();
        let part = text.chars().take(cursor).filter(|&c| c == ':').count().min(2);
        let step = [3600, 60, 1][part] * delta;
        let current = before.unwrap_or(Duration::from_secs(limits.0)).as_secs();
        let n = if wrap {
            (current as i128 + step as i128).rem_euclid(86400) as u64
        } else if step < 0 {
            current.saturating_sub(step.unsigned_abs()).max(limits.0)
        } else {
            current.saturating_add(step as u64).min(limits.1)
        };
        il.set_text(&format_duration(Duration::from_secs(n)));
        il.set_cursor_pos(cursor.min(il.text().len()));
        ev.clear();
    } else {
        il.handle_event(ev, ctx);
    }
    let after = parse_duration(&il.text()).filter(|d| (limits.0..=limits.1).contains(&d.as_secs()));
    if let Some(after) = after.filter(|value| Some(*value) != before) {
        ctx.message(command, Info::Text { id: il.vs.id, text: format_duration(after) });
    }
}

macro_rules! clock_view {
    ($name:ident, $width:expr, $wrap:expr, $command:path) => {
        impl View for $name {
            crate::impl_view_basics_field!(il);
            fn size_hint(&self) -> Option<Point> {
                Some(Point::new($width, 1))
            }
            fn size_policy(&self) -> crate::layout::SizePolicy {
                crate::layout::SizePolicy::EXPANDING_H
            }
            fn draw(&self, dc: &mut DrawCtx) {
                self.il.draw(dc);
                if self.il.vs.size.x >= 4 {
                    dc.write_str(self.il.vs.size.x - 2, 0, "▴▾", dc.color(4));
                }
            }
            fn palette(&self) -> &'static [u8] {
                self.il.palette()
            }
            fn set_state(&mut self, flag: u16, enable: bool) {
                self.il.set_state(flag, enable);
            }
            fn change_bounds(&mut self, r: Rect) {
                self.il.change_bounds(r);
            }
            fn handle_event(&mut self, ev: &mut Event, ctx: &mut Ctx) {
                let limits = self.limits();
                handle_clock(&mut self.il, limits, $wrap, $command, ev, ctx);
            }
            fn valid(&mut self, command: u16, ctx: &mut Ctx) -> bool {
                self.il.valid(command, ctx)
            }
            fn has_data(&self) -> bool {
                true
            }
            fn get_data(&self) -> Value {
                parse_duration(&self.il.text())
                    .filter(|d| (self.limits().0..=self.limits().1).contains(&d.as_secs()))
                    .map_or(Value::None, |d| Value::Str(format_duration(d)))
            }
            fn set_data(&mut self, value: &Value) {
                if let Value::Str(text) = value {
                    if let Some(d) = parse_duration(text).filter(|d| (self.limits().0..=self.limits().1).contains(&d.as_secs())) {
                        self.il.set_text(&format_duration(d));
                        self.il.select_all(false);
                    }
                }
            }
        }
    };
}
clock_view!(TimePicker, 12, true, cm::TIME_CHANGED);
clock_view!(DurationEdit, 26, false, cm::DURATION_CHANGED);
