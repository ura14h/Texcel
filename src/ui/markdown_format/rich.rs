use super::*;

use crate::document::RichAttribute;

impl TexcelApp {
    // Turns real formatting on or off in the styled live-editing view. A selection changes
    // its characters; without one, the next typed characters take the formatting.
    pub(super) fn apply_rich_modifier(
        &mut self,
        action: CellFormatAction,
        document_id: DocumentId,
        table_id: u64,
        address: CellAddress,
    ) {
        let attribute = match action {
            CellFormatAction::Bold => RichAttribute::Bold,
            CellFormatAction::Italic => RichAttribute::Italic,
            CellFormatAction::Strike => RichAttribute::Strike,
            CellFormatAction::Code => RichAttribute::Code,
        };
        let text = self.edit.editor_text();
        let char_count = text.chars().count();
        let caret = local_char_offset(text, clamp_byte_boundary(text, self.edit.cursor_byte));
        let range = self
            .text_selection
            .filter(|selection| {
                selection.document_id == document_id
                    && selection.table_id == table_id
                    && selection.address == address
                    && selection.session_id == self.edit.session_id
            })
            .map_or(caret..caret, |selection| {
                selection.start.min(char_count)..selection.end.min(char_count)
            });
        let selection = (self.edit.anchor_byte, self.edit.cursor_byte);
        let Some(rich) = self.edit.rich.as_mut() else {
            return;
        };
        let previous = rich.toggle(attribute, range.clone(), selection);
        self.request_editor_focus = true;
        if range.is_empty() {
            self.status = None;
            return;
        }
        // Refuse formatting that Markdown cannot save here instead of saving something else.
        if rich.text.to_cell_source().is_none() {
            rich.reject_toggle(previous);
            self.status = Some(Message::new("status-markdown-format-unrepresentable"));
            return;
        }
        self.edit.write_rich_source(range.clone());
        self.text_selection = Some(TextSelection {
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
