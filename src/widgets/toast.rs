//! Всплывающие уведомления (`Toast`) и подсказки (`Tooltip`).
//!
//! Оба рисуются **поверх** всего экрана — над окнами, диалогами и меню
//! их ничто не закрывает, — и не забирают фокус: пользователь продолжает
//! работать, а уведомление само исчезает через несколько секунд.
//!
//! ```text
//!                                   ╭─ ✔ Сохранено ──────────╮
//!                                   │ Файл отчёт.txt записан │
//!                                   ╰────────────────────────╯
//! ```
//!
//! Уведомление показывает программа: [`crate::Program::notify`] (или
//! [`crate::Ctx::notify`] из обработчика события представления). Новые
//! уведомления появляются в правом нижнем углу рабочего стола, старые
//! поднимаются выше. Щелчок по уведомлению закрывает его.
//!
//! Подсказка появляется, если задержать мышь над представлением, у которого
//! она есть: [`crate::Program::set_tooltip`] задаёт текст для любого
//! представления по id, а своё представление может отвечать на
//! [`crate::View::tooltip_at`] — например, разной подсказкой для разных
//! клеток таблицы.

use std::time::{Duration, Instant};

use crate::color::Attr;
use crate::drawbuf::DrawBuffer;
use crate::geometry::{Point, Rect};
use crate::text::{str_width, wrap_text};
use crate::view::DrawCtx;

/// Важность уведомления: от неё зависят значок и цвет.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ToastLevel {
    /// Просто к сведению (`ℹ`, синее).
    #[default]
    Info,
    /// Успех (`✔`, зелёное).
    Success,
    /// Предупреждение (`⚠`, жёлтое).
    Warning,
    /// Ошибка (`✖`, красное).
    Error,
}

impl ToastLevel {
    /// Значок в заголовке.
    pub fn icon(self) -> char {
        match self {
            ToastLevel::Info => 'ℹ',
            ToastLevel::Success => '✔',
            ToastLevel::Warning => '⚠',
            ToastLevel::Error => '✖',
        }
    }

    /// Цвет по умолчанию (атрибут BIOS: текст на фоне).
    pub fn default_color(self) -> Attr {
        match self {
            ToastLevel::Info => 0x1F,    // белый на синем
            ToastLevel::Success => 0x2F, // белый на зелёном
            ToastLevel::Warning => 0x60, // чёрный на жёлто-коричневом
            ToastLevel::Error => 0x4F,   // белый на красном
        }
    }
}

/// Одно уведомление.
#[derive(Clone, Debug)]
pub struct Toast {
    pub level: ToastLevel,
    /// Заголовок (в рамке, рядом со значком). Может быть пустым.
    pub title: String,
    /// Текст; длинные строки переносятся по словам.
    pub text: String,
    /// Сколько показывать; `Duration::ZERO` — пока не закроют щелчком.
    pub duration: Duration,
    /// Свой цвет вместо цвета уровня.
    pub color: Option<Attr>,
    pub(crate) shown: Instant,
}

/// Сколько показывается уведомление по умолчанию.
pub const DEFAULT_TOAST_DURATION: Duration = Duration::from_secs(4);
/// Наибольшая ширина уведомления (вместе с рамкой).
pub const TOAST_MAX_WIDTH: i32 = 44;

impl Toast {
    /// Уведомление на [`DEFAULT_TOAST_DURATION`].
    pub fn new(level: ToastLevel, title: &str, text: &str) -> Self {
        Toast { level, title: title.into(), text: text.into(), duration: DEFAULT_TOAST_DURATION, color: None, shown: Instant::now() }
    }

    /// Своё время показа (`Duration::ZERO` — бессрочно).
    pub fn with_duration(mut self, d: Duration) -> Self {
        self.duration = d;
        self
    }

    pub fn with_color(mut self, a: Attr) -> Self {
        self.color = Some(a);
        self
    }

    /// Пора убрать?
    pub fn expired(&self, now: Instant) -> bool {
        self.duration != Duration::ZERO && now.duration_since(self.shown) >= self.duration
    }

    /// Строки текста при наибольшей ширине `max_w` (без рамки).
    fn lines(&self, max_w: usize) -> Vec<String> {
        let mut out = Vec::new();
        for para in self.text.split('\n') {
            if para.is_empty() {
                out.push(String::new());
            } else {
                out.extend(wrap_text(para, max_w.max(1)));
            }
        }
        out
    }

    /// Заголовок рамки: «✔ Сохранено».
    fn heading(&self) -> String {
        if self.title.is_empty() {
            self.level.icon().to_string()
        } else {
            format!("{} {}", self.level.icon(), self.title)
        }
    }

    /// Размер уведомления (с рамкой) при наибольшей ширине `max_w`.
    pub fn size(&self, max_w: i32) -> Point {
        let inner = (max_w - 4).max(1) as usize;
        let lines = self.lines(inner);
        let text_w = lines.iter().map(|l| str_width(l)).max().unwrap_or(0);
        let head_w = str_width(&self.heading()) + 4;
        let w = (text_w + 4).max(head_w).min(max_w.max(5) as usize);
        Point::new(w as i32, lines.len() as i32 + 2)
    }

    /// Рисует уведомление в прямоугольнике `r` (координаты `dc`).
    pub fn draw(&self, dc: &mut DrawCtx, r: Rect) {
        let a = self.color.unwrap_or(self.level.default_color());
        let w = r.width().max(0) as usize;
        if w < 2 || r.height() < 2 {
            return;
        }
        let mut b = DrawBuffer::new(w);
        // Верх: ╭─ ✔ Заголовок ───╮
        b.move_char(0, '─', a, w);
        b.move_char(0, '╭', a, 1);
        b.move_char(w - 1, '╮', a, 1);
        let head = format!(" {} ", self.heading());
        b.move_str_limited(2, &head, a, w.saturating_sub(3));
        dc.write_line(r.a.x, r.a.y, w as i32, 1, &b);
        let lines = self.lines(w.saturating_sub(4));
        for y in 1..r.height() - 1 {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', a, w);
            b.move_char(0, '│', a, 1);
            b.move_char(w - 1, '│', a, 1);
            if let Some(l) = lines.get(y as usize - 1) {
                b.move_str_limited(2, l, a, w.saturating_sub(4));
            }
            dc.write_line(r.a.x, r.a.y + y, w as i32, 1, &b);
        }
        let mut b = DrawBuffer::new(w);
        b.move_char(0, '─', a, w);
        b.move_char(0, '╰', a, 1);
        b.move_char(w - 1, '╯', a, 1);
        dc.write_line(r.a.x, r.b.y - 1, w as i32, 1, &b);
    }
}

/// Раскладка уведомлений в области `area` (обычно — рабочий стол):
/// последнее — в правом нижнем углу, предыдущие — выше. Те, что не
/// поместились по высоте, не показываются (`None`).
pub fn layout_toasts(toasts: &[Toast], area: Rect) -> Vec<Option<Rect>> {
    let max_w = TOAST_MAX_WIDTH.min(area.width() - 2);
    let mut out = vec![None; toasts.len()];
    let mut bottom = area.b.y - 1;
    for (i, t) in toasts.iter().enumerate().rev() {
        let s = t.size(max_w);
        let top = bottom - s.y;
        if top < area.a.y || max_w < 5 {
            break;
        }
        let right = area.b.x - 1;
        out[i] = Some(Rect::new(right - s.x, top, right, bottom));
        bottom = top;
    }
    out
}

/// Подсказка, которая сейчас на экране.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tooltip {
    pub text: String,
    /// Точка, над которой держат мышь (абсолютные координаты).
    pub at: Point,
}

/// Задержка мыши перед показом подсказки по умолчанию.
pub const DEFAULT_TOOLTIP_DELAY: Duration = Duration::from_millis(700);
/// Цвет подсказок по умолчанию: чёрный на светло-сером.
pub const DEFAULT_TOOLTIP_COLOR: Attr = 0x70;

impl Tooltip {
    /// Где рисовать подсказку на экране `screen`: под мышью, сдвинутая
    /// так, чтобы не выходить за края (если снизу нет места — над мышью).
    pub fn rect(&self, screen: Point) -> Rect {
        let lines = wrap_text(&self.text, 40);
        let w = lines.iter().map(|l| str_width(l)).max().unwrap_or(0) as i32 + 2;
        let h = lines.len() as i32;
        let mut x = self.at.x;
        if x + w > screen.x {
            x = (screen.x - w).max(0);
        }
        let mut y = self.at.y + 1;
        if y + h > screen.y {
            y = (self.at.y - h).max(0);
        }
        Rect::new(x, y, x + w, y + h)
    }

    pub fn draw(&self, dc: &mut DrawCtx, screen: Point, color: Attr) {
        let r = self.rect(screen);
        let w = r.width().max(0) as usize;
        for (i, l) in wrap_text(&self.text, 40).iter().enumerate() {
            let mut b = DrawBuffer::new(w);
            b.move_char(0, ' ', color, w);
            b.move_str_limited(1, l, color, w.saturating_sub(1));
            dc.write_line(r.a.x, r.a.y + i as i32, w as i32, 1, &b);
        }
        dc.shadow(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_size_and_stack() {
        let t = Toast::new(ToastLevel::Success, "Сохранено", "Файл отчёт.txt записан");
        // Текст 22 + рамка и поля 4 = 26; заголовок «✔ Сохранено» короче.
        assert_eq!(t.size(44), Point::new(26, 3));
        let long = Toast::new(ToastLevel::Info, "", &"слово ".repeat(20));
        let s = long.size(20);
        assert!(s.x <= 20 && s.y > 3, "длинный текст переносится: {s:?}");
        let area = Rect::new(0, 1, 80, 24);
        let r = layout_toasts(&[t.clone(), t.clone()], area);
        // Последнее — внизу справа, первое — над ним.
        assert_eq!(r[1], Some(Rect::new(53, 20, 79, 23)));
        assert_eq!(r[0], Some(Rect::new(53, 17, 79, 20)));
        let tiny = layout_toasts(&[t], Rect::new(0, 0, 80, 3));
        assert_eq!(tiny, vec![None], "не помещается по высоте");
    }

    #[test]
    fn expiry_and_tooltip_placement() {
        let t = Toast::new(ToastLevel::Error, "x", "y").with_duration(Duration::from_millis(10));
        assert!(!t.expired(t.shown));
        assert!(t.expired(t.shown + Duration::from_millis(10)));
        assert!(!Toast::new(ToastLevel::Info, "", "").with_duration(Duration::ZERO).expired(Instant::now() + Duration::from_secs(99)));
        let tip = Tooltip { text: "Сохранить файл".into(), at: Point::new(75, 24) };
        // У правого нижнего края подсказка сдвигается влево и встаёт над мышью.
        assert_eq!(tip.rect(Point::new(80, 25)), Rect::new(64, 23, 80, 24));
    }
}
