//! Сменная построчная подсветка и диагностика версии текста.

use super::{Editor, Pos};
use crate::color::{self, Attr};
use crate::text::{ceil_boundary, floor_boundary, grapheme_ranges};

/// Семантический вид токена (цвета задаёт Editor::syntax_colors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxKind {
    Keyword,
    String,
    Number,
    Comment,
    Type,
    Punctuation,
}

/// Полуоткрытый диапазон кодовых точек одной строки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxSpan {
    pub start: usize,
    pub end: usize,
    pub kind: SyntaxKind,
}

/// Токены строки и состояние лексера для следующей строки.
#[derive(Clone, Debug, Default)]
pub struct HighlightLine {
    pub spans: Vec<SyntaxSpan>,
    pub state: u32,
}

/// Состояние первой строки — 0. Реализация должна быть детерминированной:
/// результат зависит только от строки и входного состояния.
pub trait SyntaxHighlighter {
    fn highlight_line(&self, line: &str, state: u32) -> HighlightLine;
}

/// Цвета текста токенов; фон берётся из обычного цвета Editor.
#[derive(Clone, Copy, Debug)]
pub struct SyntaxColors {
    pub keyword: Attr,
    pub string: Attr,
    pub number: Attr,
    pub comment: Attr,
    pub type_name: Attr,
    pub punctuation: Attr,
}

impl Default for SyntaxColors {
    fn default() -> Self {
        Self { keyword: 11, string: 10, number: 13, comment: 8, type_name: 14, punctuation: 7 }
    }
}

impl SyntaxColors {
    pub(super) fn apply(self, normal: Attr, kind: SyntaxKind) -> Attr {
        let token = match kind {
            SyntaxKind::Keyword => self.keyword,
            SyntaxKind::String => self.string,
            SyntaxKind::Number => self.number,
            SyntaxKind::Comment => self.comment,
            SyntaxKind::Type => self.type_name,
            SyntaxKind::Punctuation => self.punctuation,
        };
        if color::is_fg_rgb(token) {
            color::with_fg_rgb(normal, color::fg_rgb(token, &color::VGA_RGB))
        } else if color::is_fg256(token) {
            color::with_fg256(normal, color::fg256(token))
        } else {
            color::with_fore(normal, color::fore(token))
        }
    }
}

/// Важность диагностики; при пересечении сначала показывается ошибка.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

/// Диапазон диагностики в координатах Editor, сообщение для приложения.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub start: Pos,
    pub end: Pos,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

impl Diagnostic {
    pub fn new(start: Pos, end: Pos, severity: DiagnosticSeverity, message: impl Into<String>) -> Self {
        Self { start, end, severity, message: message.into() }
    }
    fn contains(&self, p: Pos) -> bool {
        if self.start == self.end {
            p == self.start
        } else {
            self.start <= p && p < self.end
        }
    }
}

#[derive(Default)]
pub(super) struct SyntaxCache {
    lines: Vec<HighlightLine>,
    dirty: usize,
}

impl Editor {
    /// Подключить подсветчик языка; текст и история отмены сохраняются.
    pub fn set_highlighter(&mut self, highlighter: impl SyntaxHighlighter + 'static) {
        self.highlighter = Some(Box::new(highlighter));
        *self.syntax_cache.get_mut() = SyntaxCache::default();
    }

    pub fn clear_highlighter(&mut self) {
        self.highlighter = None;
        *self.syntax_cache.get_mut() = SyntaxCache::default();
    }

    /// Токены строки, с учётом состояний предшествующих строк.
    pub fn syntax_line(&self, line: usize) -> Vec<SyntaxSpan> {
        self.ensure_syntax();
        self.syntax_cache.borrow().lines.get(line).map(|l| l.spans.clone()).unwrap_or_default()
    }

    pub(super) fn ensure_syntax(&self) {
        let Some(highlighter) = &self.highlighter else { return };
        let mut cache = self.syntax_cache.borrow_mut();
        let start = cache.dirty.min(cache.lines.len());
        if start == self.lines.len() && cache.lines.len() == self.lines.len() {
            return;
        }
        cache.lines.truncate(start);
        let mut state = cache.lines.last().map_or(0, |l| l.state);
        for line in &self.lines[start..] {
            let text: String = line.iter().collect();
            let mut result = highlighter.highlight_line(&text, state);
            result.spans.retain(|s| s.start < s.end && s.start < line.len());
            let boundaries: Vec<_> = std::iter::once(0).chain(grapheme_ranges(line).map(|r| r.end)).collect();
            for span in &mut result.spans {
                span.start = boundaries[boundaries.partition_point(|&b| b <= span.start).saturating_sub(1)];
                span.end = boundaries[boundaries.partition_point(|&b| b < span.end).min(boundaries.len() - 1)];
            }
            result.spans.sort_by_key(|s| s.start);
            state = result.state;
            cache.lines.push(result);
        }
        cache.dirty = self.lines.len();
    }

    /// Монотонная версия содержимого (не совпадает с modified или длиной undo).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn text_changed(&mut self, line: usize) {
        self.revision = self.revision.wrapping_add(1);
        self.diagnostics.clear();
        let cache = self.syntax_cache.get_mut();
        cache.dirty = cache.dirty.min(line);
    }

    /// Применить результат проверки только к той версии, которую проверяли.
    /// Некорректные строки/обратные диапазоны отбрасываются; столбцы
    /// ограничиваются текстом и расширяются до границ графем.
    pub fn set_diagnostics_for(&mut self, revision: u64, diagnostics: Vec<Diagnostic>) -> bool {
        if revision != self.revision {
            return false;
        }
        self.diagnostics = diagnostics
            .into_iter()
            .filter_map(|mut d| {
                if d.start > d.end || d.start.line >= self.lines.len() || d.end.line >= self.lines.len() {
                    return None;
                }
                d.start.col = floor_boundary(&self.lines[d.start.line], d.start.col);
                d.end.col = ceil_boundary(&self.lines[d.end.line], d.end.col);
                Some(d)
            })
            .collect();
        true
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Самая важная диагностика в позиции; пригодна для строки состояния.
    pub fn diagnostic_at(&self, pos: Pos) -> Option<&Diagnostic> {
        self.diagnostics.iter().filter(|d| d.contains(pos)).min_by_key(|d| d.severity)
    }

    pub(super) fn diagnostic_color(&self, pos: Pos, attr: Attr, selected: bool) -> Attr {
        let Some(d) = self.diagnostic_at(pos) else {
            return attr;
        };
        let attr = if selected {
            attr
        } else {
            color::with_fore(
                attr,
                match d.severity {
                    DiagnosticSeverity::Error => 12,
                    DiagnosticSeverity::Warning => 14,
                    DiagnosticSeverity::Info => 11,
                },
            )
        };
        attr | color::UNDERLINE
    }
}
