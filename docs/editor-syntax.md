# Подсветка и диагностика Editor

```rust
use tvision::*;
let mut editor = Editor::new(Rect::new(0, 0, 80, 20), None, None, None);
editor.set_text("fn main() { let n = 1; }");
editor.set_highlighter(RustHighlighter);
let version = editor.revision();
editor.set_diagnostics_for(version, vec![Diagnostic::new(
    Pos::new(0, 16), Pos::new(0, 17), DiagnosticSeverity::Warning,
    "Неиспользуемая переменная",
)]);
```

Запуск примера: `cargo run --example editor_syntax`.

## Свой язык

Реализуйте `SyntaxHighlighter::highlight_line(&self, line, state)`.
Верните `HighlightLine { spans, state }`; исходное состояние первой строки
равно 0, состояние результата поступает следующей строке. `SyntaxSpan`
содержит полуоткрытый диапазон кодовых точек и `SyntaxKind`:
Keyword, String, Number, Comment, Type или Punctuation.
Результат должен зависеть только от строки и входного состояния.

Цвета задаются `editor.syntax_colors`; меняется цвет текста, фон остаётся
цветом Editor. `clear_highlighter()` отключает подсветку. `syntax_line(n)`
возвращает актуальные диапазоны. Кэш хранится построчно, при изменении
пересчитывается изменённая строка и её продолжение; неизменённый префикс
сохраняется. Первая подсветка обрабатывает весь документ в UI-потоке.

RustHighlighter — лёгкая лексическая подсветка по
[Rust Reference](https://doc.rust-lang.org/reference/tokens.html):
ключевые слова, типы, числа, строки, raw-строки и
[вложенные комментарии](https://doc.rust-lang.org/reference/comments.html).
Это не полный лексер/парсер Rust: например, идентификаторы определяются
средствами char, без полной таблицы XID и семантического анализа.

## Диагностика

`Diagnostic` хранит start/end (`Pos`), severity (Error, Warning, Info)
и message. Диапазон расширяется до границ графем; обратные диапазоны и
несуществующие строки отбрасываются. Пустой диапазон отмечает одну позицию,
включая конец строки. Ошибка при пересечении важнее предупреждения.

Получите текст и `revision()` для анализатора, а результат применяйте через
`set_diagnostics_for(version, diagnostics)`: `false` означает, что текст
уже изменился. Любая правка, undo/redo или set_text сбрасывает старую
диагностику. Версия — счётчик правок, не флаг modified и не номер undo.
Сами проверки и источник диагностики определяет приложение; библиотека
не запускает rustc и не подключает LSP автоматически.

Диагностика выделяется цветом важности и подчёркиванием; выбранный текст
сохраняет цвет выделения и подчёркивание. `diagnostic_at(pos)` возвращает
сообщение для строки состояния/подсказки; `diagnostics()` — весь список.
Подчёркивание представлено `color::UNDERLINE` и поддержано ANSI и SVG.

Editor уже используется в TVCreator как Memo; подсветчик подключается
кодом приложения, отдельного виджета или зависимости Rust не требуется.
