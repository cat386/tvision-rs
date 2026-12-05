//! Внешний вид: символы ветвей `TreeGlyphs` и цвета `TreeColors`.

use crate::color::Attr;

/// Символы для рисования дерева.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeGlyphs {
    /// Вертикальная линия предка: `│`.
    pub vert: char,
    /// Ответвление к не последнему ребёнку: `├`.
    pub tee: char,
    /// Ответвление к последнему ребёнку: `└`.
    pub corner: char,
    /// Горизонтальная линия у листа: `─`.
    pub horiz: char,
    /// Свёрнутый узел: `▸`.
    pub collapsed: char,
    /// Раскрытый узел: `▾`.
    pub expanded: char,
    /// Внутри флажка: отмечен, частично, не отмечен.
    pub check_on: char,
    pub check_partial: char,
    pub check_off: char,
}

impl TreeGlyphs {
    /// Символы по умолчанию (псевдографика Unicode).
    pub const UNICODE: TreeGlyphs =
        TreeGlyphs {
            vert: '│', tee: '├', corner: '└', horiz: '─', collapsed: '▸', expanded: '▾', check_on: 'X', check_partial: '-', check_off: ' '
        };
    /// Только ASCII — для терминалов без псевдографики.
    pub const ASCII: TreeGlyphs =
        TreeGlyphs { vert: '|', tee: '+', corner: '`', horiz: '-', collapsed: '+', expanded: '-', check_on: 'X', check_partial: '-', check_off: ' ' };
}

impl Default for TreeGlyphs {
    fn default() -> Self {
        TreeGlyphs::UNICODE
    }
}

/// Цвета дерева.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeColors {
    pub normal: Attr,
    /// Курсор, когда дерево в фокусе.
    pub cursor: Attr,
    /// Курсор, когда дерево не в фокусе.
    pub cursor_inactive: Attr,
    /// Линии ветвей и стрелки.
    pub lines: Attr,
}

/// Цвета на случай, если у владельца нет подходящей палитры.
pub const DEFAULT_TREE_COLORS: TreeColors = TreeColors { normal: 0x1E, cursor: 0x2F, cursor_inactive: 0x30, lines: 0x17 };
