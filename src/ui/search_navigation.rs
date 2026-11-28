//! Moving the sheet's selection between search matches.

use super::*;

impl TexcelApp {
    /// Finishes a step whose results are current: lists the matches or moves to one.
    pub(super) fn finish_search_step(&mut self, step: SearchStep) {
        match step {
            SearchStep::Next => self.move_to_adjacent_search_hit(true),
            SearchStep::Previous => self.move_to_adjacent_search_hit(false),
            SearchStep::List => {
                if let Some(dialog) = self.search_dialog.as_mut() {
                    dialog.list_visible = true;
                    if let Some(results) = dialog.results.as_ref() {
                        dialog.message = Some(super::search_actions::search_summary(results));
                    }
                }
            }
            SearchStep::ReplaceOne | SearchStep::ReplaceCell | SearchStep::ReplaceAll => {}
        }
    }

    /// Moves to the first match after (or before) the active cell in table, row, and column
    /// order, wrapping round at the end.
    fn move_to_adjacent_search_hit(&mut self, forward: bool) {
        let Some(dialog) = self.search_dialog.as_ref() else {
            return;
        };
        let Some(document) = self.workspace.documents.get(&dialog.document_id) else {
            return;
        };
        let Some(results) = dialog.results.as_ref() else {
            return;
        };
        if results.hits.is_empty() {
            self.set_search_message(Message::new("dialog-search-not-found"));
            return;
        }
        let order = |table_id: u64| {
            document
                .tables
                .iter()
                .position(|table| table.id == table_id)
                .unwrap_or(usize::MAX)
        };
        let active_table = document.active_table;
        let Some(active) = document.view(active_table).map(|view| view.active_cell()) else {
            return;
        };
        let here = (order(active_table), active.row, active.column);
        let place = |hit: &crate::structure::SearchHit| {
            (order(hit.table_id), hit.address.row, hit.address.column)
        };
        let index = if forward {
            results
                .hits
                .iter()
                .position(|hit| place(hit) > here)
                .unwrap_or(0)
        } else {
            results
                .hits
                .iter()
                .rposition(|hit| place(hit) < here)
                .unwrap_or(results.hits.len() - 1)
        };
        self.move_to_search_hit(index);
    }

    /// Moves the selection to one match, switching tables when it lies in another. Within the
    /// searched selection only the active cell moves, so the selection keeps its cells and the
    /// results stay current; elsewhere the match becomes the selection.
    pub(super) fn move_to_search_hit(&mut self, index: usize) {
        let Some((document_id, scope, table_id, address, count)) =
            self.search_dialog.as_ref().and_then(|dialog| {
                let results = dialog.results.as_ref()?;
                let hit = results.hits.get(index)?;
                Some((
                    dialog.document_id,
                    dialog.scope,
                    hit.table_id,
                    hit.address,
                    results.hits.len(),
                ))
            })
        else {
            return;
        };
        if self.workspace.active_document != Some(document_id) {
            return;
        }
        let shows_table = |app: &Self| {
            app.workspace
                .documents
                .get(&document_id)
                .is_some_and(|document| document.active_table == table_id)
        };
        if !shows_table(self) {
            self.select_table_from_chrome(table_id);
            if !shows_table(self) {
                return;
            }
        }
        let Some(view) = self
            .workspace
            .documents
            .get_mut(&document_id)
            .and_then(|document| document.view_mut(table_id))
        else {
            return;
        };
        if !(scope == SearchScope::Selection && view.move_active_cell_within_selection(address)) {
            view.set_selection(CellRange::single(address));
        }
        self.request_scroll_to_address = Some((document_id, table_id, address));
        if let Some(dialog) = self.search_dialog.as_mut() {
            dialog.table_id = table_id;
            dialog.current = Some(index);
            dialog.message = Some(
                Message::new("dialog-search-position")
                    .with_number("current", index as i64 + 1)
                    .with_number("total", count as i64),
            );
        }
    }
}
