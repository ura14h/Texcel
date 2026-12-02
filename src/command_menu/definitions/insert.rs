use super::{MenuAction, MenuCheck, MenuEntry, MenuShortcut, action};
use MenuEntry::Action as A;
use MenuShortcut::CommandShift as Shift;

// Enabled only while a cell or the formula bar takes text; it breaks the line at the caret.
const INSERT_LINE_BREAK: MenuAction = action(
    "insert.line_break",
    "insert-line-break",
    MenuShortcut::LineBreak,
    MenuCheck::None,
);

// R for rows and C for columns; plain Ctrl/Cmd+R and +C already fill right and copy.
const INSERT_ROWS: MenuAction = action("insert.rows", "insert-row", Shift('R'), MenuCheck::None);
const INSERT_COLUMNS: MenuAction = action(
    "insert.columns",
    "insert-column",
    Shift('C'),
    MenuCheck::None,
);

pub(super) const INSERT: &[MenuEntry] = &[
    A(&INSERT_LINE_BREAK),
    MenuEntry::Separator,
    A(&INSERT_ROWS),
    A(&INSERT_COLUMNS),
];
