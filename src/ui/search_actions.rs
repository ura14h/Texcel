//! What the Find and Replace windows do: run a search on the file worker, then move to a
//! match, list the matches, or replace them. Each document window has its own window and
//! each document at most one running search, whose result reaches that document's window.

use super::*;

impl TexcelApp {
    /// Opens the Find or Replace window of this document window, or turns the open one into
    /// that kind, keeping what was typed.
    pub(super) fn start_search_dialog(&mut self, kind: SearchDialogKind) {
        let Some(document) = self.workspace.active_document() else {
            return;
        };
        let Some(table) = document.active_table() else {
            return;
        };
        if let Some(dialog) = self
            .search_dialog
            .as_mut()
            .filter(|dialog| dialog.document_id == document.id)
        {
            dialog.kind = kind;
            dialog.replace_preview = None;
            dialog.focus_query = true;
            return;
        }
        // Like Excel, a selection of several cells limits the search to it; one cell means
        // the whole table.
        let several_cells = document.view(table.id).is_some_and(|view| {
            let (start, end) = view.selection.normalized();
            view.selected_ranges().count() > 1 || start != end
        });
        self.search_dialog = Some(SearchDialogState {
            kind,
            document_id: document.id,
            table_id: table.id,
            query: String::new(),
            replacement: String::new(),
            scope: if several_cells {
                SearchScope::Selection
            } else {
                SearchScope::Table
            },
            representation: crate::structure::SearchRepresentation::Source,
            case_sensitive: false,
            regular_expression: false,
            whole_cell: false,
            message: None,
            results: None,
            list_visible: false,
            current: None,
            replace_preview: None,
            focus_query: true,
        });
    }

    /// Closes the search window, stops its running search, and gives the keys back to the
    /// sheet.
    pub(super) fn close_search_dialog(&mut self) {
        if let Some(dialog) = self.search_dialog.take()
            && let Some(pending) = self.pending_searches.remove(&dialog.document_id)
        {
            self.file_worker.cancel(pending.token);
        }
        self.request_grid_focus = true;
    }

    /// Runs one step of the search window. Moving and listing use the results when they
    /// still match the document and the conditions, and search first otherwise, so each
    /// step is one action for the user.
    pub(super) fn run_search_step(&mut self, step: SearchStep) {
        let Some(document_id) = self
            .search_dialog
            .as_ref()
            .filter(|dialog| !dialog.query.is_empty())
            .map(|dialog| dialog.document_id)
        else {
            return;
        };
        // The search reads the document, so a cell being edited is entered first.
        if self.edit.is_editing() && self.edit_document_id == Some(document_id) {
            self.commit_edit(None);
            if self.edit.is_editing() {
                self.set_search_message(Message::new("dialog-search-busy"));
                return;
            }
        }
        match step {
            SearchStep::Next | SearchStep::Previous | SearchStep::List => {
                if self.search_results_are_current() {
                    self.finish_search_step(step);
                } else {
                    self.submit_search(step);
                }
            }
            // Like Excel, Replace changes the active cell when it is a match and otherwise moves
            // to the next match. Whether it is one is read from current results, so without them
            // the search runs first and this step is taken again on its result.
            SearchStep::ReplaceOne => {
                if !self.search_results_are_current() {
                    self.submit_search(SearchStep::ReplaceOne);
                } else if self.active_cell_search_hit().is_some() {
                    self.submit_search(SearchStep::ReplaceCell);
                } else {
                    self.finish_search_step(SearchStep::Next);
                }
            }
            SearchStep::ReplaceCell => self.submit_search(SearchStep::ReplaceCell),
            SearchStep::ReplaceAll => self.submit_search(SearchStep::ReplaceAll),
        }
    }

    /// Tells whether the window's results were made from the document and conditions as they
    /// are now.
    pub(super) fn search_results_are_current(&self) -> bool {
        let Some(dialog) = self.search_dialog.as_ref() else {
            return false;
        };
        let current = self
            .workspace
            .documents
            .get(&dialog.document_id)
            .and_then(|document| search_job_key(document, dialog));
        dialog
            .results
            .as_ref()
            .is_some_and(|results| Some(&results.key) == current.as_ref())
    }

    /// Returns the index of the match at the active cell, if the active cell is one.
    pub(super) fn active_cell_search_hit(&self) -> Option<usize> {
        let dialog = self.search_dialog.as_ref()?;
        let document = self.workspace.documents.get(&dialog.document_id)?;
        let table_id = document.active_table;
        let active = document.view(table_id)?.active_cell();
        dialog
            .results
            .as_ref()?
            .hits
            .iter()
            .position(|hit| hit.table_id == table_id && hit.address == active)
    }

    /// Sends the search for one step to the file worker, replacing any search still running
    /// for this document.
    fn submit_search(&mut self, step: SearchStep) {
        let Some(dialog) = self.search_dialog.as_ref() else {
            return;
        };
        let Some(document) = self.workspace.documents.get(&dialog.document_id) else {
            return;
        };
        if self.pending_structures.contains_key(&document.id)
            || self.pending_history_restores.contains_key(&document.id)
            || self.pending_saves.contains_key(&document.id)
        {
            self.set_search_message(Message::new("dialog-search-busy"));
            return;
        }
        let Some(key) = search_job_key(document, dialog) else {
            self.set_search_message(Message::new("dialog-search-target-required"));
            return;
        };
        let replacement = matches!(step, SearchStep::ReplaceCell | SearchStep::ReplaceAll)
            .then(|| dialog.replacement.clone());
        // Replace prepares the active cell alone, by the same path as Replace All.
        let ranges = if step == SearchStep::ReplaceCell {
            let table_id = document.active_table;
            let Some(active) = document.view(table_id).map(|view| view.active_cell()) else {
                return;
            };
            vec![(table_id, CellRange::single(active))]
        } else {
            key.ranges.clone()
        };
        let snapshot = self
            .calculation_snapshots
            .get(&document.id)
            .filter(|(revision, _)| *revision == document.calculation_revision);
        let request = crate::structure::SearchRequest {
            structure: search_structure_request(document, document.active_table),
            language: self.language,
            query: dialog.query.clone(),
            replacement: replacement.clone(),
            ranges,
            case_sensitive: dialog.case_sensitive,
            regular_expression: dialog.regular_expression,
            whole_cell: dialog.whole_cell,
            representation: dialog.representation,
            formula_results_revision: snapshot.map(|(revision, _)| *revision),
            formula_results: snapshot.map(|(_, results)| Arc::clone(results)),
        };
        let document_id = document.id;
        let token = self.next_job_token(document_id, document.revision);
        if let Some(previous) = self.pending_searches.remove(&document_id) {
            self.file_worker.cancel(previous.token);
        }
        match self.file_worker.search(token, request) {
            Ok(()) => {
                self.pending_searches.insert(
                    document_id,
                    PendingSearch {
                        token,
                        key,
                        step,
                        replacement,
                    },
                );
                self.set_search_message(Message::new("dialog-search-preparing"));
            }
            Err(error) => self.set_search_message(submit_error_message(error)),
        }
    }

    /// Takes a finished search for this window: keeps its matches, then does the step it was
    /// run for. A result made for other conditions or another version is dropped.
    pub(super) fn receive_search_result(
        &mut self,
        pending: PendingSearch,
        prepared: crate::structure::PreparedSearch,
    ) {
        let Some(dialog) = self
            .search_dialog
            .as_ref()
            .filter(|dialog| dialog.document_id == pending.key.document_id)
        else {
            return;
        };
        let current_key = self
            .workspace
            .documents
            .get(&dialog.document_id)
            .and_then(|document| search_job_key(document, dialog));
        let current = current_key.as_ref() == Some(&pending.key)
            && prepared.document_revision == pending.key.document_revision
            && prepared.calculation_revision == pending.key.calculation_revision
            && pending
                .replacement
                .as_ref()
                .is_none_or(|replacement| *replacement == dialog.replacement);
        if !current {
            self.set_search_message(Message::new("dialog-search-stale"));
            return;
        }
        let results = self.search_results(pending.key, pending.replacement, prepared);
        let summary = search_summary(&results);
        match pending.step {
            SearchStep::Next | SearchStep::Previous | SearchStep::List | SearchStep::ReplaceOne => {
                if let Some(dialog) = self.search_dialog.as_mut() {
                    dialog.results = Some(results);
                    dialog.current = None;
                    dialog.message = Some(summary);
                }
                if pending.step == SearchStep::ReplaceOne {
                    // The results are current now, so this decides on the active cell.
                    self.run_search_step(SearchStep::ReplaceOne);
                } else {
                    self.finish_search_step(pending.step);
                }
            }
            SearchStep::ReplaceCell => {
                // A cell whose replacement equals its text has nothing to change. After a
                // replacement the document changed, so the next match is found by a new search.
                if results.prepared.is_none() || self.apply_search_results(results) {
                    self.run_search_step(SearchStep::Next);
                }
            }
            SearchStep::ReplaceAll => {
                if let Some(dialog) = self.search_dialog.as_mut() {
                    dialog.message = Some(if results.prepared.is_some() {
                        Message::new("dialog-replace-all-summary")
                            .with_number("matches", results.total_matches as i64)
                            .with_number("cells", results.matched_cells as i64)
                    } else {
                        Message::new("dialog-search-none")
                    });
                    dialog.replace_preview = Some(results);
                }
            }
        }
    }

    /// Keeps the matches of a finished search in table, row, and column order. Formula cells
    /// left out for lacking a current result are counted, not listed.
    fn search_results(
        &self,
        key: SearchJobKey,
        replacement: Option<String>,
        prepared: crate::structure::PreparedSearch,
    ) -> SearchResults {
        let table_order = self
            .workspace
            .documents
            .get(&key.document_id)
            .map(|document| {
                document
                    .tables
                    .iter()
                    .map(|table| table.id)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let position = |table_id: u64| {
            table_order
                .iter()
                .position(|id| *id == table_id)
                .unwrap_or(usize::MAX)
        };
        let mut hits = prepared
            .hits
            .into_iter()
            .filter(|hit| !search_hit_was_skipped(hit))
            .collect::<Vec<_>>();
        hits.sort_by_key(|hit| (position(hit.table_id), hit.address.row, hit.address.column));
        SearchResults {
            key,
            replacement,
            hits,
            matched_cells: prepared.matched_cells,
            total_matches: prepared.total_matches,
            truncated: prepared.hits_truncated,
            skipped_non_fresh: prepared.skipped_non_fresh,
            document_revision: prepared.document_revision,
            calculation_revision: prepared.calculation_revision,
            prepared: prepared.prepared,
        }
    }

    /// Applies a prepared replacement after checking it was made for the document, view, and
    /// conditions as they are now. Returns whether it was applied.
    pub(super) fn apply_search_results(&mut self, results: SearchResults) -> bool {
        let document_id = results.key.document_id;
        let current = self.search_dialog.as_ref().is_some_and(|dialog| {
            results.replacement.as_ref() == Some(&dialog.replacement)
                && self
                    .workspace
                    .documents
                    .get(&document_id)
                    .and_then(|document| search_job_key(document, dialog))
                    .as_ref()
                    == Some(&results.key)
        });
        let Some(prepared) = results.prepared else {
            return false;
        };
        let current = current
            && self
                .workspace
                .documents
                .get(&document_id)
                .is_some_and(|document| {
                    document.revision == results.document_revision
                        && document.calculation_revision == results.calculation_revision
                        && prepared.calculation_revision == results.calculation_revision
                        && document.view(prepared.view_table_id).is_some_and(|view| {
                            view.layout.revision() == prepared.view_layout_revision
                        })
                });
        if !current {
            self.set_search_message(Message::new("dialog-search-replace-stale"));
            self.status = Some(Message::new(
                "status-search-replace-document-or-view-changed",
            ));
            return false;
        }
        let applied = self.workspace.documents.get_mut(&document_id).map_or_else(
            || Err(Message::new("status-document-not-found")),
            |document| {
                let (target, retired) =
                    document
                        .execute_prepared_structure(prepared)
                        .map_err(|error| {
                            Message::new("status-operation-failed-detail")
                                .with_message("detail", crate::i18n::document_error_message(error))
                        })?;
                document.select_table(target.0);
                let reset = document.take_calculation_reset_snapshot();
                let source = document.source.as_deref().cloned();
                Ok((retired, reset, source))
            },
        );
        match applied {
            Ok((retired, reset, source)) => {
                if let Some(tables) = retired {
                    self.queue_retired_structure_tables(tables);
                }
                if let Some(backing) = self.file_backings.get_mut(&document_id) {
                    backing.source = source;
                }
                self.clear_calculation_jobs_for_reset(document_id);
                if let Some(snapshot) = reset {
                    let revision = self
                        .workspace
                        .documents
                        .get(&document_id)
                        .map_or(0, |document| document.calculation_revision);
                    let token = self.next_job_token(document_id, revision);
                    self.initialize_calculation_shared(token, snapshot);
                }
                let done = Message::new("status-done-replaced")
                    .with_number("count", results.total_matches as i64);
                if let Some(dialog) = self.search_dialog.as_mut() {
                    dialog.results = None;
                    dialog.current = None;
                    dialog.replace_preview = None;
                    dialog.message = Some(done.clone());
                }
                self.status = Some(done);
                true
            }
            Err(message) => {
                self.set_search_message(message.clone());
                self.status = Some(message);
                false
            }
        }
    }

    /// Shows a message in the search window, if one is open.
    pub(super) fn set_search_message(&mut self, message: Message) {
        if let Some(dialog) = self.search_dialog.as_mut() {
            dialog.message = Some(message);
        }
    }

    /// Checks that a data edit result still matches its request.
    pub(super) fn data_edit_job_key_is_current(&self, key: &DataEditJobKey) -> bool {
        self.data_edit_dialog
            .as_ref()
            .filter(|dialog| dialog.document_id == key.document_id)
            .and_then(|dialog| {
                self.workspace
                    .documents
                    .get(&key.document_id)
                    .and_then(|document| data_edit_job_key(document, dialog))
            })
            .as_ref()
            == Some(key)
    }
}

/// Tells whether a worker entry is a formula cell left out for lacking a current result.
fn search_hit_was_skipped(hit: &crate::structure::SearchHit) -> bool {
    match hit.result_state {
        Some(crate::structure::SearchResultState::Missing) => true,
        Some(crate::structure::SearchResultState::Calculation(status)) => {
            status != crate::document::CalcStatus::Fresh
        }
        _ => false,
    }
}

/// Summarizes a search: how many cells match, and the cells it could not list or read.
pub(super) fn search_summary(results: &SearchResults) -> Message {
    let tail = match (results.truncated, results.skipped_non_fresh > 0) {
        (true, true) => Message::new("dialog-search-summary-tail-both")
            .with_number("count", results.skipped_non_fresh as i64),
        (true, false) => Message::new("dialog-search-summary-truncated"),
        (false, true) => Message::new("dialog-search-summary-skipped")
            .with_number("count", results.skipped_non_fresh as i64),
        (false, false) => Message::new("dialog-empty-tail"),
    };
    Message::new("dialog-search-summary")
        .with_number("matches", results.total_matches as i64)
        .with_number("cells", results.matched_cells as i64)
        .with_message("tail", tail)
}
