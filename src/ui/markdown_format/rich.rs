use super::*;

use crate::markdown_adapter::{RichAttribute, RichText};

impl TexcelApp {
    // Turns real formatting on or off in the styled live-editing view. A selection changes
    // its characters; without one, the whole cell is formatted. The outer range's format
    // replaces partial formats of the same kind inside it.
    pub(super) fn apply_rich_modifier(
        &mut self,
        action: CellFormatAction,
        document_id: DocumentId,
        table_id: u64,
        address: CellAddress,
    ) {
        let char_count = self.edit.editor_text().chars().count();
        let range = self
            .text_selection
            .filter(|selection| {
                selection.document_id == document_id
                    && selection.table_id == table_id
                    && selection.address == address
                    && selection.session_id == self.edit.session_id
            })
            .map_or(0..char_count, |selection| {
                selection.start.min(char_count)..selection.end.min(char_count)
            });
        let selection = (self.edit.anchor_byte, self.edit.cursor_byte);
        let Some(rich) = self.edit.rich.as_mut() else {
            return;
        };
        let previous = rich.toggle(rich_attribute(action), range.clone(), selection);
        self.request_editor_focus = true;
        // Refuse formatting that Markdown cannot save here instead of saving something else.
        if rich.text.to_cell_source().is_none() {
            rich.reject_toggle(previous);
            self.status = Some(Message::new(format_unrepresentable_key(action)));
            return;
        }
        self.edit.write_rich_source(range.clone());
        self.text_selection = (range.start < range.end).then_some(TextSelection {
            document_id,
            table_id,
            address,
            session_id: self.edit.session_id,
            buffer_revision: self.edit.buffer_revision,
            start: range.start,
            end: range.end,
        });
        self.status = None;
    }
}

/// Maps a format command to the character attribute it changes.
pub(super) fn rich_attribute(action: CellFormatAction) -> RichAttribute {
    match action {
        CellFormatAction::Bold => RichAttribute::Bold,
        CellFormatAction::Italic => RichAttribute::Italic,
        CellFormatAction::Strike => RichAttribute::Strike,
        CellFormatAction::Code => RichAttribute::Code,
    }
}

/// Names the message for formatting that Markdown cannot save.
pub(super) fn format_unrepresentable_key(action: CellFormatAction) -> &'static str {
    if action == CellFormatAction::Code {
        "status-markdown-code-unrepresentable"
    } else {
        "status-markdown-format-unrepresentable"
    }
}

/// Reports whether every visible character of a Markdown cell has the format, or `None`
/// when the cell holds syntax the styled model cannot keep.
pub(super) fn whole_cell_has_format(raw: &str, action: CellFormatAction) -> Option<bool> {
    let rich = RichText::parse_cell_source(raw)?;
    Some(rich.has_attribute(rich_attribute(action), 0..rich.styles.len()))
}

/// Formats a whole Markdown cell: `on` sets or clears the format for every character, and
/// `None` toggles it from the cell's current state. The whole-cell format replaces partial
/// formats inside. Returns `None` when the styled model cannot keep or save the cell.
pub(super) fn whole_cell_format_source(
    raw: &str,
    action: CellFormatAction,
    on: Option<bool>,
) -> Option<String> {
    let mut rich = RichText::parse_cell_source(raw)?;
    let all = 0..rich.styles.len();
    let attribute = rich_attribute(action);
    let on = on.unwrap_or_else(|| !rich.has_attribute(attribute, all.clone()));
    let before = rich.clone();
    rich.set_attribute(attribute, all, on);
    if rich.same_content(&before) {
        return Some(raw.to_owned());
    }
    rich.to_cell_source()
}
