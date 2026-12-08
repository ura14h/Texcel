use super::*;

impl TexcelApp {
    // Open the system file picker for a supported document.
    pub(super) fn choose_file_to_open(&mut self) {
        let selected = rfd::FileDialog::new()
            .set_title(text(self.language, "dialog-open-title"))
            // Windows and GTK select the first choice, so Markdown is the default; each
            // format follows as the save dialog offers them, and the combined choice is last.
            .add_filter(
                text(self.language, "file-filter-markdown"),
                &["md", "markdown"],
            )
            .add_filter(text(self.language, "file-filter-csv"), &["csv"])
            .add_filter(text(self.language, "file-filter-tsv"), &["tsv"])
            .add_filter(text(self.language, "file-filter-html"), &["html", "htm"])
            .add_filter(text(self.language, "file-filter-xlsx"), &["xlsx"])
            .add_filter(text(self.language, "file-filter-ods"), &["ods"])
            .add_filter(
                text(self.language, "file-filter-supported"),
                &["md", "markdown", "csv", "tsv", "html", "htm", "xlsx", "ods"],
            )
            .pick_files();
        if let Some(paths) = selected {
            self.queue_open_paths(paths);
        }
    }

    // Create a new editable Markdown document.
    pub(super) fn create_new_document(&mut self, name: String) -> Result<(), Message> {
        if self.edit.is_editing() {
            self.commit_edit(None);
        }
        let document_id = self.workspace.reserve_document_id();
        let name = if name.trim().is_empty() {
            text(self.language, "document-default-name")
        } else {
            name.trim().to_owned()
        };
        // GFM needs a header, separator, and body row for a new editable table.
        let mut source =
            crate::markdown_adapter::MarkdownDocument::parse(b"|  |\n| --- |\n|  |\n".to_vec())
                .map_err(|error| {
                    Message::new("status-new-document-failed")
                        .with_message("detail", crate::i18n::markdown_error_message(error))
                })?;
        if source.tables.len() != 1 {
            return Err(Message::new("status-new-markdown-table-failed"));
        }
        source.make_blank_new_document_body_trimmable();
        let mut document =
            source.to_document_with_language(document_id, name.clone(), self.language);
        if let Some(table) = document.tables.first_mut() {
            let (rows, columns) = source.source_extent(0).unwrap_or((1, 1));
            // Keep the parser's blank body row in source, but not in the new sheet extent.
            let placeholder_cells = table
                .stored_cells()
                .filter(|(address, cell)| {
                    (address.row >= rows || address.column >= columns)
                        && matches!(&cell.input, CellInput::Text(value) if value.is_empty())
                })
                .map(|(address, _)| address)
                .collect::<Vec<_>>();
            for address in placeholder_cells {
                table.apply_snapshot_cell(address, None);
            }
            table.set_dimensions(rows, columns);
        }
        let source = SourceDocument::Markdown(Arc::new(source));
        document.set_source(Some(Arc::new(source)));
        for view in document.views.values_mut() {
            view.header_row = Some(0);
        }
        let calculation = CalculationSnapshot::from_document(&document, false);
        self.workspace.insert_loaded_document(document);
        let token = self.next_job_token(document_id, 0);
        self.initialize_calculation(token, calculation);
        self.grid_focused = false;
        self.request_grid_focus = true;
        self.request_scroll_to_selection = false;
        Ok(())
    }

    // Check pending edits and begin the requested document close.
    pub(super) fn request_close_document(&mut self, document_id: DocumentId) {
        self.restore_pending_text_growth_draft(document_id);
        if self.pending_structures.contains_key(&document_id)
            || self.pending_history_restores.contains_key(&document_id)
            || self.pending_exports.contains_key(&document_id)
            || self.pending_export_writes.contains_key(&document_id)
        {
            self.status = Some(Message::new("status-finish-pending-operation-before-close"));
            return;
        }
        if self.pending_saves.contains_key(&document_id) {
            self.close_after_save.insert(document_id);
            self.status = Some(Message::new("status-document-closes-after-save"));
            return;
        }
        if self.edit.is_editing()
            && self.edit_document_id == Some(document_id)
            && !self.document_has_unsaved_changes(document_id)
        {
            self.commit_edit(None);
        }
        let requires_save = self.document_has_unsaved_changes(document_id);
        if requires_save {
            self.pending_close_document = Some(document_id);
        } else {
            self.close_document_now(document_id);
        }
    }

    // Remove a document and update the active tab selection.
    pub(super) fn close_document_now(&mut self, document_id: DocumentId) {
        self.close_document_now_with_recovery(document_id, false);
    }

    /// Marks a loaded document to replace the startup document. The startup document stays
    /// until the loaded one is ready to show, so its window never goes blank between them.
    pub(super) fn close_startup_placeholder_for_load(&mut self, loaded: DocumentId) {
        // A load into the startup document's own id replaces it outright.
        if self
            .startup_placeholder
            .is_some_and(|(placeholder, _)| placeholder == loaded)
        {
            self.startup_placeholder = None;
            return;
        }
        if self.startup_placeholder.is_some() && self.startup_placeholder_successor.is_none() {
            self.startup_placeholder_successor = Some(loaded);
        }
    }

    /// Closes the startup document once the document replacing it has fitted its columns,
    /// in the same pass that moves that document into the window.
    pub(super) fn settle_startup_placeholder(&mut self) {
        let Some(successor) = self.startup_placeholder_successor else {
            return;
        };
        if self.opening_fits.contains_key(&successor) {
            return;
        }
        self.startup_placeholder_successor = None;
        if self.workspace.documents.contains_key(&successor) {
            self.close_untouched_startup_placeholder();
        }
    }

    /// Closes the document created for an empty application start if nobody has touched it.
    fn close_untouched_startup_placeholder(&mut self) {
        let Some((document_id, initial_revision)) = self.startup_placeholder else {
            return;
        };
        let untouched = self
            .workspace
            .documents
            .get(&document_id)
            .is_some_and(|document| document.revision == initial_revision)
            && !self.document_has_unsaved_changes(document_id)
            && !(self.edit.is_editing() && self.edit_document_id == Some(document_id));
        if untouched {
            self.close_document_now(document_id);
        }
    }

    // Removes one document, keeping or deleting its recovery record as asked.
    pub(super) fn close_document_now_with_recovery(
        &mut self,
        document_id: DocumentId,
        keep_recovery: bool,
    ) {
        if !keep_recovery {
            self.restore_pending_text_growth_draft(document_id);
        }
        if !keep_recovery
            && self.edit.is_editing()
            && self
                .edit_document_id
                .or_else(|| self.workspace.active_document().map(|document| document.id))
                == Some(document_id)
        {
            self.pending_close_document = Some(document_id);
            self.status = Some(Message::new("status-finish-pending-input-before-close"));
            return;
        }
        if !keep_recovery && self.pending_recovered_cell_edits.contains_key(&document_id) {
            self.pending_close_document = Some(document_id);
            self.status = Some(Message::new("status-finish-pending-input-before-close"));
            return;
        }
        if self.workspace.remove_document(document_id).is_none() {
            return;
        }
        self.cancel_auto_fit_for(document_id);
        self.pending_recovered_cell_edits.remove(&document_id);
        self.recovered_documents_needing_save.remove(&document_id);
        if self.edit_document_id == Some(document_id) {
            self.edit.reset();
            self.edit_document_id = None;
        }
        if self
            .startup_placeholder
            .is_some_and(|(placeholder, _)| placeholder == document_id)
        {
            self.startup_placeholder = None;
        }
        self.user_file_paths.remove(&document_id);
        self.file_backings.remove(&document_id);
        self.import_origins.remove(&document_id);
        self.minimap_caches.remove(&document_id);
        self.forget_accesskit_document(document_id);
        if self
            .save_conflict_dialog
            .is_some_and(|prompt| prompt.document_id == document_id)
        {
            self.save_conflict_dialog = None;
        }
        if keep_recovery {
            self.recovery_keys.remove(&document_id);
        } else if let Some(key) = self.recovery_keys.remove(&document_id) {
            self.queue_recovery_remove(key);
        }
        self.recovery_schedules.remove(&document_id);
        self.pending_recovery_flushes.remove(&document_id);
        self.pending_save_recovery_generations.remove(&document_id);
        self.import_reports.remove(&document_id);
        self.export_configs.remove(&document_id);
        self.clear_calculation_jobs_for_reset(document_id);
        self.grid_row_layouts
            .retain(|(stored_document, _), _| *stored_document != document_id);
        self.pending_close_document = None;
        self.close_after_save.remove(&document_id);
        self.close_after_save_edit.remove(&document_id);
        self.request_grid_focus = true;
        self.request_scroll_to_selection = false;
    }

    /// Discards the selected document's draft after the user chooses to close it.
    pub(super) fn discard_and_close_document(&mut self, document_id: DocumentId) {
        self.pending_close_document = None;
        if self.edit.is_editing() && self.edit_document_id == Some(document_id) {
            self.cancel_edit();
        }
        self.pending_recovered_cell_edits.remove(&document_id);
        self.close_document_now(document_id);
    }

    // Draw and handle the unsaved document close prompt.
    pub(super) fn draw_close_document_dialog(&mut self, ctx: &egui::Context) {
        let Some(document_id) = self.pending_close_document else {
            return;
        };
        #[cfg(test)]
        self.test_close_button_rects.clear();
        let name = self.workspace.documents.get(&document_id).map_or_else(
            || text(self.language, "dialog-document-name"),
            |document| document.name.clone(),
        );
        let mut save = false;
        let mut discard = false;
        let mut cancel = false;
        let modal_id = Id::unique("close_document_dialog");
        let save_key =
            self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Enter, self.edit.composing);
        let cancel_key =
            self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Escape, self.edit.composing);
        egui::Modal::new(modal_id).show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 40.0).clamp(320.0, 520.0);
            ui.set_min_width(width.min(460.0));
            ui.set_max_width(width);
            visual::dialog_surface(ui, |ui| {
                visual::prepare_dialog_body(ui);
                visual::dialog_title(ui, &text(self.language, "dialog-unsaved-title"));
                visual::group_gap(ui);
                ui.label(
                    Message::new("dialog-unsaved-body")
                        .with_text("name", &name)
                        .resolve(self.language),
                );
                ui.separator();
                let responses = visual::dialog_actions(
                    ui,
                    144.0,
                    &[
                        visual::DialogAction::default_action(
                            text(self.language, "action-save-close"),
                            true,
                        ),
                        visual::DialogAction::other(
                            text(self.language, "action-discard-changes"),
                            true,
                        ),
                        visual::DialogAction::cancel(text(self.language, "action-cancel")),
                    ],
                );
                #[cfg(test)]
                for (key, response) in ["save", "discard", "cancel"].into_iter().zip(&responses) {
                    self.test_close_button_rects.insert(key, response.rect);
                }
                save |= responses[0].clicked();
                discard |= responses[1].clicked();
                cancel |= responses[2].clicked();
            });
        });
        if cancel || cancel_key {
            self.pending_close_document = None;
        } else if discard {
            self.discard_and_close_document(document_id);
        } else if save || save_key {
            self.save_and_close_document(document_id);
        }
    }
}
