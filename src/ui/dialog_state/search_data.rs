use super::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::ui) enum SearchScope {
    #[default]
    Selection,
    Table,
    Document,
}

/// Which of the two modeless windows is open: finding only, or finding and replacing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ui) enum SearchDialogKind {
    Find,
    Replace,
}

/// What a search is run for, done once its result arrives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ui) enum SearchStep {
    /// Move to the match after the active cell.
    Next,
    /// Move to the match before the active cell.
    Previous,
    /// List every match.
    List,
    /// Replace the matches in the active cell when it is a match, then move to the next match;
    /// otherwise move to the next match. Decided on current results, searched first if needed.
    ReplaceOne,
    /// Prepare and apply the replacement of the active cell alone (part of `ReplaceOne`).
    ReplaceCell,
    /// Prepare every replacement for the user to confirm.
    ReplaceAll,
}

/// The search dialog of one document window. It is modeless: the sheet stays usable while it
/// is open, and moving between matches moves the sheet's selection.
#[derive(Debug)]
pub(in crate::ui) struct SearchDialogState {
    pub(in crate::ui) kind: SearchDialogKind,
    pub(in crate::ui) document_id: DocumentId,
    /// The table shown in the window, which the selection and table scopes refer to.
    pub(in crate::ui) table_id: u64,
    pub(in crate::ui) query: String,
    pub(in crate::ui) replacement: String,
    pub(in crate::ui) scope: SearchScope,
    pub(in crate::ui) representation: crate::structure::SearchRepresentation,
    pub(in crate::ui) case_sensitive: bool,
    pub(in crate::ui) regular_expression: bool,
    pub(in crate::ui) whole_cell: bool,
    pub(in crate::ui) message: Option<Message>,
    /// The matches of the latest search, for moving between them and for the list.
    pub(in crate::ui) results: Option<SearchResults>,
    /// Whether the list of matches is shown (after Find All).
    pub(in crate::ui) list_visible: bool,
    /// The match the selection was last moved to, as an index into the results.
    pub(in crate::ui) current: Option<usize>,
    /// A prepared Replace All, shown for the user to confirm before it is applied.
    pub(in crate::ui) replace_preview: Option<SearchResults>,
    pub(in crate::ui) focus_query: bool,
}

/// One finished search: its matches in table, row, and column order, and what it covered.
#[derive(Debug)]
pub(in crate::ui) struct SearchResults {
    pub(in crate::ui) key: SearchJobKey,
    /// The replacement text the search prepared, for a replacing step.
    pub(in crate::ui) replacement: Option<String>,
    pub(in crate::ui) hits: Vec<crate::structure::SearchHit>,
    pub(in crate::ui) matched_cells: usize,
    pub(in crate::ui) total_matches: usize,
    pub(in crate::ui) truncated: bool,
    pub(in crate::ui) skipped_non_fresh: usize,
    pub(in crate::ui) document_revision: u64,
    pub(in crate::ui) calculation_revision: u64,
    pub(in crate::ui) prepared: Option<crate::document::PreparedStructure>,
}

/// What a search covers and under which conditions. Moving the active cell between matches
/// changes none of it, so moving never makes the results stale.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::ui) struct SearchJobKey {
    pub(in crate::ui) document_id: DocumentId,
    pub(in crate::ui) document_revision: u64,
    pub(in crate::ui) calculation_revision: u64,
    /// The table the selection and table scopes read; zero for the whole document.
    pub(in crate::ui) table_id: u64,
    pub(in crate::ui) view_layout_revision: u64,
    pub(in crate::ui) query: String,
    pub(in crate::ui) scope: SearchScope,
    pub(in crate::ui) representation: crate::structure::SearchRepresentation,
    pub(in crate::ui) case_sensitive: bool,
    pub(in crate::ui) regular_expression: bool,
    pub(in crate::ui) whole_cell: bool,
    pub(in crate::ui) ranges: Vec<(u64, CellRange)>,
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct PendingSearch {
    pub(in crate::ui) token: JobToken,
    pub(in crate::ui) key: SearchJobKey,
    pub(in crate::ui) step: SearchStep,
    /// The replacement text sent with a replacing step.
    pub(in crate::ui) replacement: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ui) enum DataEditKind {
    TrimWhitespace,
    SplitColumn,
    JoinColumns,
    Transpose,
    SortRows,
    DetectDuplicates,
    RemoveDuplicates,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::ui) struct SortKeyEditor {
    /// The sort column, chosen from the table's saved range.
    pub(in crate::ui) column: usize,
    pub(in crate::ui) kind: crate::structure::SortValueKind,
    pub(in crate::ui) descending: bool,
}

#[derive(Debug)]
pub(in crate::ui) struct DataEditDialogState {
    pub(in crate::ui) document_id: DocumentId,
    pub(in crate::ui) table_id: u64,
    pub(in crate::ui) kind: DataEditKind,
    pub(in crate::ui) range: CellRange,
    pub(in crate::ui) range_text: String,
    pub(in crate::ui) selected_ranges: Vec<CellRange>,
    pub(in crate::ui) delimiter: String,
    pub(in crate::ui) destination_column: String,
    pub(in crate::ui) overwrite: bool,
    pub(in crate::ui) sort_keys: Vec<SortKeyEditor>,
    /// The first row's text of each column in the saved range, which the sort column list
    /// names its columns with when that row is the header.
    pub(in crate::ui) sort_column_headers: Vec<String>,
    pub(in crate::ui) preview: Option<crate::structure::PreparedDataEdit>,
    pub(in crate::ui) preview_key: Option<DataEditJobKey>,
    pub(in crate::ui) message: Option<Message>,
}

impl DataEditDialogState {
    /// Copies editable values while removing state tied to a prior worker preview.
    pub(in crate::ui) fn submission_snapshot(&self) -> Self {
        Self {
            document_id: self.document_id,
            table_id: self.table_id,
            kind: self.kind,
            range: self.range,
            range_text: self.range_text.clone(),
            selected_ranges: self.selected_ranges.clone(),
            delimiter: self.delimiter.clone(),
            destination_column: self.destination_column.clone(),
            overwrite: self.overwrite,
            sort_keys: self.sort_keys.clone(),
            sort_column_headers: self.sort_column_headers.clone(),
            preview: None,
            preview_key: None,
            message: self.message.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::ui) struct DataEditJobKey {
    pub(in crate::ui) document_id: DocumentId,
    pub(in crate::ui) document_revision: u64,
    pub(in crate::ui) calculation_revision: u64,
    pub(in crate::ui) table_id: u64,
    pub(in crate::ui) view_layout_revision: u64,
    pub(in crate::ui) current_selection: Vec<CellRange>,
    pub(in crate::ui) kind: DataEditKind,
    pub(in crate::ui) range: CellRange,
    pub(in crate::ui) range_text: String,
    pub(in crate::ui) selected_ranges: Vec<CellRange>,
    pub(in crate::ui) delimiter: String,
    pub(in crate::ui) destination_column: String,
    pub(in crate::ui) overwrite: bool,
    pub(in crate::ui) sort_keys: Vec<SortKeyEditor>,
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct PendingDataEdit {
    pub(in crate::ui) token: JobToken,
    pub(in crate::ui) key: DataEditJobKey,
}
