use super::*;

impl TexcelApp {
    /// Applies the live-editing rules to the open edit: Markdown documents in live mode edit
    /// styled text, everything else edits the source. Reports fallbacks in the status bar.
    pub(super) fn refresh_rich_edit(&mut self, ctx: &egui::Context) {
        if self.refresh_edit_view_now()
            && let Some(document_id) = self.edit_document_id
        {
            // The editor now shows another text; keep its caret on the same character.
            set_editor_selection(
                ctx,
                editor_id(document_id, self.edit.session_id),
                self.edit.editor_text(),
                self.edit.anchor_byte,
                self.edit.cursor_byte,
            );
            self.text_selection = None;
        }
        if std::mem::take(&mut self.edit.rich_unsupported_notice) {
            self.status = Some(Message::new("status-live-edit-source-fallback"));
        }
        if std::mem::take(&mut self.edit.rich_format_dropped) {
            self.status = Some(Message::new("status-live-edit-format-dropped"));
        }
    }

    /// Starts or stops the styled view for the open edit; returns whether the editor text
    /// changed form. A new edit session needs no caret fix, because its editor is fresh.
    pub(super) fn refresh_edit_view_now(&mut self) -> bool {
        if !self.edit.is_editing() {
            return false;
        }
        let Some(document) = self
            .edit_document_id
            .and_then(|document_id| self.workspace.documents.get(&document_id))
        else {
            return false;
        };
        let markdown = matches!(
            document.source.as_deref(),
            Some(SourceDocument::Markdown(_))
        );
        let live = document.display_mode == crate::document::DocumentDisplayMode::Live;
        let string_cell = self
            .edit
            .table_id
            .zip(self.edit.address)
            .and_then(|(table_id, address)| {
                let table = document.tables.iter().find(|table| table.id == table_id)?;
                Some(table.is_string_cell(address))
            })
            .unwrap_or(false);
        self.edit.rich_allowed = markdown && live;
        self.edit.string_cell = string_cell;
        let mut refresh = self.edit.refresh_rich();
        if refresh == crate::document::RichRefresh::Started && !self.rich_matches_document() {
            self.edit.reject_rich();
            self.edit.rich_unsupported_notice = true;
            refresh = crate::document::RichRefresh::Stopped;
        }
        refresh != crate::document::RichRefresh::Unchanged
    }

    // Checks the styled view against the document's own parse of the unchanged cell, which
    // also resolves reference links that a cell alone cannot.
    fn rich_matches_document(&self) -> bool {
        let Some(rich) = &self.edit.rich else {
            return true;
        };
        let Some(document) = self
            .edit_document_id
            .and_then(|document_id| self.workspace.documents.get(&document_id))
        else {
            return true;
        };
        let Some(SourceDocument::Markdown(markdown)) = document.source.as_deref() else {
            return true;
        };
        let Some((table_index, address)) = self
            .edit
            .table_id
            .and_then(|table_id| {
                document
                    .tables
                    .iter()
                    .position(|table| table.id == table_id)
            })
            .zip(self.edit.address)
        else {
            return true;
        };
        let Some(display) = markdown.cell_display_for_source(
            table_index,
            address.row,
            address.column,
            &self.edit.buffer,
        ) else {
            return true;
        };
        let text = rich.text.text.as_str();
        let visible = if display.literal_marker_consumed {
            text.strip_prefix('\'')
        } else {
            Some(text)
        };
        let document_links = display.runs.iter().any(|run| run.link);
        let rich_links = rich.text.styles.iter().any(|style| style.link.is_some());
        visible == Some(display.plain_text.as_str()) && (!document_links || rich_links)
    }
}
