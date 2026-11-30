//!  Tracks cell editing text, IME composition, and commit keys.

use super::*;
use crate::markdown_adapter::RichText;

// Sources longer than this are edited as Markdown text, so typing never re-saves a huge cell.
const MAX_RICH_SOURCE_BYTES: usize = 16 * 1024;

/// What a styled-view refresh did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RichRefresh {
    Unchanged,
    Started,
    Rebuilt,
    Stopped,
    Unsupported,
}

// Where the active input is displayed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditTarget {
    Cell,
    FormulaBar,
}

// Describes what arrow keys do in the active edit session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EditMode {
    Input,
    #[default]
    Edit,
    FormulaReference,
}

// A key kind that describes an editing key event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputKey {
    Enter,
    AltEnter,
    Tab,
    Escape,
    F2,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

// How the UI handles an editing key: commit, cancel, or move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputAction {
    PropagateToIme,
    InsertLineBreak,
    CommitAndMoveDown,
    CommitAndMoveUp,
    CommitAndMoveRight,
    CommitAndMoveLeft,
    Cancel,
    ToggleMode,
    MoveSelection,
    Ignore,
}

// The source buffer and IME composition state shared by the cell and formula bar.
#[derive(Clone, Debug, Default)]
pub struct EditSession {
    pub table_id: Option<TableId>,
    pub address: Option<CellAddress>,
    pub target: Option<EditTarget>,
    pub mode: EditMode,
    pub original: Option<CellInput>,
    pub buffer: String,
    /// Absolute UTF-8 offsets used when a long edit buffer is shown through a bounded window.
    pub anchor_byte: usize,
    pub cursor_byte: usize,
    pub edit_window_start: Option<usize>,
    pub composing: bool,
    /// Keeps a recovered selection anchor until the user interacts with its editor.
    pub preserve_recovered_anchor: bool,
    // A generation number that keeps egui edit widget state separate for each session.
    pub session_id: u64,
    // A generation number for cached views of the current text buffer.
    pub buffer_revision: u64,
    /// The styled view of a Markdown cell in live editing; `None` edits the source itself.
    /// While it is set, `anchor_byte` and `cursor_byte` index its text, not `buffer`.
    pub rich: Option<RichEditState>,
    /// Whether the document and display mode let this cell use the styled view.
    pub rich_allowed: bool,
    /// Whether the cell keeps a leading `=` as text instead of a formula.
    pub string_cell: bool,
    /// A source already found to hold syntax the styled view cannot keep.
    pub rich_unsupported_source: Option<String>,
    /// Set when the styled view had to fall back to source editing; the UI reports it once.
    pub rich_unsupported_notice: bool,
    /// Set when formatting Markdown cannot express was dropped; the UI reports it once.
    pub rich_format_dropped: bool,
    /// Whether this session already reported a value too long for the styled view.
    pub rich_too_long_noticed: bool,
}

impl EditSession {
    // Returns whether text editing is active.
    pub fn is_editing(&self) -> bool {
        self.target.is_some()
    }

    // Starts editing a cell and copies its source input into the shared buffer.
    pub fn begin(
        &mut self,
        table_id: TableId,
        address: CellAddress,
        original: CellInput,
        target: EditTarget,
    ) {
        self.session_id = self.session_id.saturating_add(1).max(1);
        self.mark_buffer_changed();
        self.table_id = Some(table_id);
        self.address = Some(address);
        self.buffer = original.source_text();
        self.anchor_byte = self.buffer.len();
        self.cursor_byte = self.buffer.len();
        self.edit_window_start = None;
        self.original = Some(original);
        self.target = Some(target);
        self.mode = EditMode::Edit;
        self.composing = false;
        self.preserve_recovered_anchor = false;
        self.rich = None;
        self.rich_allowed = false;
        self.string_cell = false;
        self.rich_unsupported_source = None;
        self.rich_unsupported_notice = false;
        self.rich_format_dropped = false;
        self.rich_too_long_noticed = false;
    }

    // Changes the input target between the formula bar and cell while keeping uncommitted text.
    pub fn switch_target(&mut self, target: EditTarget) {
        if self.is_editing() {
            self.target = Some(target);
        }
    }

    // Updates the IME composition state received from the UI.
    pub fn set_composing(&mut self, composing: bool) {
        self.composing = composing;
    }

    // Invalidates cached views after the source text changes.
    pub fn mark_buffer_changed(&mut self) {
        self.buffer_revision = self.buffer_revision.saturating_add(1);
    }

    // Passes IME keys through and classifies other editing keys as actions.
    pub fn key_action(&self, key: InputKey, shift: bool) -> InputAction {
        if self.composing {
            return InputAction::PropagateToIme;
        }
        match (self.is_editing(), key, shift) {
            (true, InputKey::AltEnter, _) => InputAction::InsertLineBreak,
            (true, InputKey::F2, _) => InputAction::ToggleMode,
            (true, InputKey::Enter, false) => InputAction::CommitAndMoveDown,
            (true, InputKey::Enter, true) => InputAction::CommitAndMoveUp,
            (true, InputKey::Tab, false) => InputAction::CommitAndMoveRight,
            (true, InputKey::Tab, true) => InputAction::CommitAndMoveLeft,
            (true, InputKey::Escape, _) => InputAction::Cancel,
            (true, InputKey::ArrowUp, false) => match self.mode {
                EditMode::Input => InputAction::CommitAndMoveUp,
                EditMode::Edit | EditMode::FormulaReference => InputAction::MoveSelection,
            },
            (true, InputKey::ArrowDown, false) => match self.mode {
                EditMode::Input => InputAction::CommitAndMoveDown,
                EditMode::Edit | EditMode::FormulaReference => InputAction::MoveSelection,
            },
            (true, InputKey::ArrowLeft, false) => match self.mode {
                EditMode::Input => InputAction::CommitAndMoveLeft,
                EditMode::Edit | EditMode::FormulaReference => InputAction::MoveSelection,
            },
            (true, InputKey::ArrowRight, false) => match self.mode {
                EditMode::Input => InputAction::CommitAndMoveRight,
                EditMode::Edit | EditMode::FormulaReference => InputAction::MoveSelection,
            },
            (
                true,
                InputKey::ArrowUp
                | InputKey::ArrowDown
                | InputKey::ArrowLeft
                | InputKey::ArrowRight,
                true,
            ) => InputAction::MoveSelection,
            (
                false,
                InputKey::ArrowUp
                | InputKey::ArrowDown
                | InputKey::ArrowLeft
                | InputKey::ArrowRight,
                _,
            ) => InputAction::MoveSelection,
            _ => InputAction::Ignore,
        }
    }

    // Builds committed input from the shared buffer.
    pub fn completed_input(&self) -> Option<CellInput> {
        self.original
            .as_ref()
            .map(|original| original.edited_source(self.buffer.clone()))
    }

    // Discards uncommitted edits and returns to the initial state.
    pub fn reset(&mut self) {
        let next_session_id = self.session_id.saturating_add(1).max(1);
        *self = Self {
            session_id: next_session_id,
            ..Self::default()
        };
    }
}

impl EditSession {
    /// Returns the text the editor shows: the styled view's text, or the source.
    pub fn editor_text(&self) -> &str {
        self.rich
            .as_ref()
            .map_or(self.buffer.as_str(), |rich| rich.text.text.as_str())
    }

    // Reports whether a text is a formula for this cell.
    fn is_formula_text(&self, text: &str) -> bool {
        !self.string_cell && text.starts_with('=')
    }

    /// Starts, rebuilds, or stops the styled view so it matches the source and the rules.
    pub fn refresh_rich(&mut self) -> RichRefresh {
        let eligible =
            self.rich_allowed && self.is_editing() && !self.is_formula_text(&self.buffer);
        let too_long = self.buffer.len() > MAX_RICH_SOURCE_BYTES;
        if eligible && too_long && self.rich.is_none() && !self.rich_too_long_noticed {
            self.rich_too_long_noticed = true;
            self.rich_unsupported_notice = true;
        }
        let wanted = eligible
            && !too_long
            && self.rich_unsupported_source.as_deref() != Some(self.buffer.as_str());
        if !wanted {
            return if self.stop_rich() {
                RichRefresh::Stopped
            } else {
                RichRefresh::Unchanged
            };
        }
        if self
            .rich
            .as_ref()
            .is_some_and(|rich| rich.synced_source == self.buffer)
        {
            return RichRefresh::Unchanged;
        }
        let Some(text) = RichText::parse_cell_source(&self.buffer) else {
            self.reject_rich();
            self.rich_unsupported_notice = true;
            return RichRefresh::Unsupported;
        };
        // Commands that rewrite the source also set the selection in source bytes.
        let anchor = remap_byte(&self.buffer, self.anchor_byte, &text.text);
        let cursor = remap_byte(&self.buffer, self.cursor_byte, &text.text);
        let selection = (self.anchor_byte, self.cursor_byte);
        let refresh = if let Some(rich) = &mut self.rich {
            rich.replace(text, self.buffer.clone(), selection);
            RichRefresh::Rebuilt
        } else {
            self.rich = Some(RichEditState::new(text, self.buffer.clone()));
            RichRefresh::Started
        };
        self.anchor_byte = anchor;
        self.cursor_byte = cursor;
        self.edit_window_start = None;
        refresh
    }

    /// Drops the styled view for this source and edits the Markdown text instead.
    pub fn reject_rich(&mut self) {
        self.stop_rich();
        self.rich_unsupported_source = Some(self.buffer.clone());
    }

    // Ends the styled view and moves the selection into the source text.
    fn stop_rich(&mut self) -> bool {
        let Some(rich) = self.rich.take() else {
            return false;
        };
        // A command that rewrote the source already set the selection in source bytes.
        if rich.synced_source == self.buffer {
            self.anchor_byte = remap_byte(&rich.text.text, self.anchor_byte, &self.buffer);
            self.cursor_byte = remap_byte(&rich.text.text, self.cursor_byte, &self.buffer);
        }
        true
    }

    /// Replaces the editor text, keeping styles in the styled view and writing the source.
    /// Returns `false` when styling had to be dropped to save the text as Markdown.
    pub fn set_editor_text(&mut self, text: &str, selection: (usize, usize)) -> bool {
        let composing = self.composing;
        let Some(rich) = &mut self.rich else {
            if self.buffer != text {
                text.clone_into(&mut self.buffer);
                self.mark_buffer_changed();
            }
            return true;
        };
        if rich.text.text == text {
            return true;
        }
        let changed = rich.apply_text(text, selection, composing);
        self.write_rich_source(changed)
    }

    /// Writes the styled view to the source. A formula is written as typed.
    pub fn write_rich_source(&mut self, changed: std::ops::Range<usize>) -> bool {
        let string_cell = self.string_cell;
        let Some(rich) = &mut self.rich else {
            return true;
        };
        let (source, kept_all) = if !string_cell && rich.text.text.starts_with('=') {
            (rich.text.text.clone(), true)
        } else {
            match rich.text.to_cell_source_lossy(changed) {
                Some((source, kept)) => {
                    let kept_all = kept == rich.text;
                    rich.text = kept;
                    (source, kept_all)
                }
                None => (self.buffer.clone(), false),
            }
        };
        rich.synced_source.clone_from(&source);
        if self.buffer != source {
            self.buffer = source;
            self.mark_buffer_changed();
        }
        kept_all
    }
}

// Moves a byte offset to the same character position in another text.
fn remap_byte(from: &str, byte: usize, to: &str) -> usize {
    let mut byte = byte.min(from.len());
    while !from.is_char_boundary(byte) {
        byte -= 1;
    }
    let characters = from[..byte].chars().count();
    to.char_indices()
        .nth(characters)
        .map_or(to.len(), |(index, _)| index)
}
