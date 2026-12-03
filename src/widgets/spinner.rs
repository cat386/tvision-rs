//! Индикатор занятости (`Spinner`): крутящийся значок и надпись.
//!
//! Нужен там, где длительность работы неизвестна и полоса выполнения
//! ([`crate::ProgressBar`]) ничего не скажет: «Подключение…», «Поиск…».
//! Значок меняется по часам, а программа перерисовывает экран примерно
//! десять раз в секунду, поэтому анимация идёт сама — ничего вызывать не
//! нужно. Когда работа закончена, [`Spinner::finish`] заменяет значок на
//! `✔` или `✖`.
//!
//! ```text
//!  ⠹ Подключение к серверу…      ✔ Готово
//! ```

use std::time::{Duration, Instant};

use crate::drawbuf::DrawBuffer;
use crate::geometry::{Point, Rect};
use crate::text::str_width;
use crate::view::{DrawCtx, View, ViewState};

/// Палитра (индексы палитры диалога): 1 — надпись (статический текст),
/// 2 — значок (как горячая буква метки).
pub const SPINNER_PALETTE: &[u8] = b"\x06\x09";

/// Набор кадров анимации.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SpinnerStyle {
    /// Точки Брайля `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` — современный вид.
    #[default]
    Dots,
    /// Палочка `| / - \` — работает в любом шрифте.
    Line,
    /// Четверти круга `◐◓◑◒`.
    Circle,
    /// Растущие столбики `▁▃▅▇▅▃`.
    Bars,
}

impl SpinnerStyle {
    /// Кадры и время показа одного кадра.
    pub fn frames(self) -> (&'static [char], Duration) {
        match self {
            SpinnerStyle::Dots => (&['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'], Duration::from_millis(80)),
            SpinnerStyle::Line => (&['|', '/', '-', '\\'], Duration::from_millis(130)),
            SpinnerStyle::Circle => (&['◐', '◓', '◑', '◒'], Duration::from_millis(120)),
            SpinnerStyle::Bars => (&['▁', '▃', '▅', '▇', '▅', '▃'], Duration::from_millis(100)),
        }
    }
}

/// Состояние индикатора.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinnerState {
    /// Крутится.
    Running,
    /// Остановлен без значка (пауза).
    Stopped,
    /// Закончено успешно (`✔`).
    Done,
    /// Закончено с ошибкой (`✖`).
    Failed,
}

/// Индикатор занятости.
pub struct Spinner {
    pub vs: ViewState,
    pub style: SpinnerStyle,
    /// Надпись справа от значка.
    pub text: String,
    state: SpinnerState,
    started: Instant,
}

impl Spinner {
    /// Крутящийся индикатор с надписью (высота — одна строка).
    pub fn new(bounds: Rect, text: &str) -> Self {
        Spinner { vs: ViewState::new(bounds), style: SpinnerStyle::Dots, text: text.into(), state: SpinnerState::Running, started: Instant::now() }
    }

    pub fn with_style(mut self, style: SpinnerStyle) -> Self {
        self.style = style;
        self
    }

    pub fn state(&self) -> SpinnerState {
        self.state
    }

    pub fn is_running(&self) -> bool {
        self.state == SpinnerState::Running
    }

    /// Запустить снова (анимация — с первого кадра).
    pub fn start(&mut self, text: &str) {
        self.text = text.into();
        self.state = SpinnerState::Running;
        self.started = Instant::now();
    }

    /// Остановить: значок пропадает, надпись остаётся.
    pub fn stop(&mut self) {
        self.state = SpinnerState::Stopped;
    }

    /// Закончить: `✔` (успех) или `✖` (ошибка) и новая надпись.
    pub fn finish(&mut self, ok: bool, text: &str) {
        self.state = if ok { SpinnerState::Done } else { SpinnerState::Failed };
        self.text = text.into();
    }

    /// Кадр анимации через `elapsed` после запуска.
    pub fn frame_at(style: SpinnerStyle, elapsed: Duration) -> char {
        let (frames, step) = style.frames();
        let i = (elapsed.as_millis() / step.as_millis().max(1)) as usize % frames.len();
        frames[i]
    }

    /// Значок сейчас (`' '` — остановлен).
    pub fn glyph(&self) -> char {
        match self.state {
            SpinnerState::Running => Self::frame_at(self.style, self.started.elapsed()),
            SpinnerState::Stopped => ' ',
            SpinnerState::Done => '✔',
            SpinnerState::Failed => '✖',
        }
    }
}

impl View for Spinner {
    fn size_hint(&self) -> Option<Point> {
        Some(Point::new(str_width(&self.text) as i32 + 2, 1))
    }
    crate::impl_view_basics!();

    fn draw(&self, dc: &mut DrawCtx) {
        let w = self.vs.size.x.max(0) as usize;
        let (text, icon) = (dc.color(1), dc.color(2));
        let mut b = DrawBuffer::new(w);
        b.move_char(0, ' ', text, w);
        b.move_char(0, self.glyph(), icon, 1);
        b.move_str_limited(2, &self.text, text, w.saturating_sub(2));
        dc.write_line(0, 0, self.vs.size.x, 1, &b);
    }

    fn palette(&self) -> &'static [u8] {
        SPINNER_PALETTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_clock() {
        let ms = Duration::from_millis;
        assert_eq!(Spinner::frame_at(SpinnerStyle::Line, ms(0)), '|');
        assert_eq!(Spinner::frame_at(SpinnerStyle::Line, ms(130)), '/');
        assert_eq!(Spinner::frame_at(SpinnerStyle::Line, ms(130 * 4)), '|', "по кругу");
        assert_eq!(Spinner::frame_at(SpinnerStyle::Dots, ms(85)), '⠙');
        let mut s = Spinner::new(Rect::new(0, 0, 20, 1), "Поиск…");
        assert!(s.is_running());
        s.finish(false, "Не найдено");
        assert_eq!(s.glyph(), '✖');
        assert_eq!(s.state(), SpinnerState::Failed);
        s.stop();
        assert_eq!(s.glyph(), ' ');
    }
}
