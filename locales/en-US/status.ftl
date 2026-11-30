status-value-nonnegative-required = Enter a number greater than or equal to zero.
status-file-format-required = Choose an HTML, CSV, TSV, Markdown, or XLSX file.
status-file-open-error = Could not open {$path}: { $cause }
status-csv-table-structure-fixed = CSV documents contain one table, so tables cannot be added, copied, or deleted.
status-finish-ime-before-table-change = Finish IME input before changing the table.
status-markdown-column-alignment-available = Markdown column alignment is available for Markdown documents.
status-markdown-alignment-no-columns = Select a column inside the table to change its alignment.
status-settings-location-unavailable = The operating system settings location is unavailable.
status-paste-after-history-restore = Wait for Undo or Redo to finish restoring before pasting.
status-import-formatting-only = Some formatting was not imported. Select Details to see the report.
status-link-type-unavailable = This link type cannot be opened.
status-report-save-in-progress = The report is currently being saved.
status-single-range-required = Select one range for this command.
status-document-save-in-progress = This document is currently being saved.
status-export-in-progress = Another export is in progress.
status-export-document-required = There is no document to export.
status-export-cancel-failed = Could not cancel the export.
status-export-file-not-created = No export file was created.
status-export-report-txt-required = Save the export report as a .txt file.
status-save-paused-during-export = This document cannot be saved while export is running.
status-export-target-document-required = There is no export target document.
status-copy-table-required = There is no table to copy.
status-copy-fill-range-required = Select a range to fill with copied cells.
status-copy-range-too-large = The copy range is too large. Select a smaller range.
status-sheet-link-navigation-unsupported = Navigation to another cell is not supported yet.
status-cell-reference-or-range-required = Enter a cell reference or range (for example, C12 or A1:D20).
status-cell-edit-single-range-required = Select one range to edit a cell.
status-filtered-copy-rows-empty = There are no rows to copy after filtering.
status-fill-handle-direction = Drag the fill handle up, down, left, or right.
status-link-edit-single-range-required = Select one range to edit a link.
status-layout-unchanged = Layout was not changed.
status-report-saving = Saving report…
status-finish-bulk-operation-before-save = Finish preparing or restoring bulk edits before saving.
status-fill-down-multiple-rows-required = Select multiple rows to fill downward.
status-save-document-required = There is no document to save.
status-save-table-required = There is no table to save.
status-save-unavailable = Saving cannot start. You can try again from the dialog.
status-finish-pending-work-before-table-change = Wait for saving, structure changes, and exports to finish before changing a table.
status-export-paused-during-save = Cannot start an export while saving.
status-undo-redo-after-save = Wait for saving to finish before using Undo or Redo.
status-document-closes-after-save = The document will close after saving finishes.
status-row-column-change-after-save = Wait for saving to finish before changing rows or columns.
status-paste-after-save = Wait for saving to finish before pasting.
status-open-document-first = Open a CSV, Markdown, or XLSX document first.
status-first-row-column-limit = The first row or column cannot move any farther.
status-bulk-operation-in-progress = Another bulk operation is being prepared.
status-fill-right-multiple-columns-required = Select multiple columns to copy to the right.
status-size-unchanged = Size was not changed.
status-target-table-required = There is no target table.
status-formula-markdown-format-unsupported = Markdown formatting cannot be applied to a formula source.
status-markdown-code-unrepresentable = This text cannot be represented as inline code without changing its value.
status-markdown-format-unrepresentable = This formatting cannot be applied without changing the cell value.
status-live-edit-source-fallback = This cell is edited as Markdown source: live editing cannot show it as formatted text because it holds an image, HTML, a reference link, or a very long value.
status-live-edit-format-dropped = Some formatting cannot be saved in Markdown here and was removed.
status-markdown-link-unrepresentable = This cell cannot be represented as a Markdown link without changing its value.
status-structure-history-document-changed = The document changed, so the structure history was not applied.
status-search-replace-document-or-view-changed = The document or view changed, so the replacement was not applied.
status-cell-coordinate-out-of-bounds = This cell is outside the available sheet.
status-table-id-allocation-failed = Could not assign a new table ID.
status-finish-pending-input-before-close = Finish the pending input before closing the document.
status-structure-history-restoring = Restoring structure Undo or Redo…
status-structure-history-restore-cancelled = Structure history restore cancelled.
status-finish-pending-operation-before-close = Wait for the current operation to finish before closing the document.
status-row-column-change-preparing = Preparing row or column changes…
status-row-column-operation-single-range-required = Select one range for a row or column operation.
status-finish-row-column-preparation-before-layout-change = Finish preparing the row or column change before changing size, merging, or freezing.
status-xlsx-sheet-name-order-available = Sheet names and order can only be changed for XLSX sheets.
status-table-management-format-required = Table management requires a Markdown or XLSX document.
status-settings-save-failed-before-exit = Settings could not be saved. Try closing the window again to exit.
status-import-report-txt-required = Save import reports as .txt files.
status-source-file-info-unavailable = The source file information is unavailable.
status-paste-target-table-unavailable = The paste target table is unavailable.
status-paste-target-view-unavailable = The paste target view is unavailable.
status-paste-target-single-rectangle-required = Select one rectangular range as the paste target.
status-paste-clipboard-limit-exceeded = Clipboard content exceeds the paste limit.
status-selected-cell-link-unavailable = The selected cell has no link.
status-selected-table-view-unavailable = The selected table view is unavailable.
status-selection-count = { $count } cells selected ({ $rows }R × { $columns }C)
status-done-saved = Saved “{ $name }”.
status-done-exported = { $count ->
    [one] Exported 1 file.
   *[other] Exported { $count } files.
}
status-done-report-saved = Saved the report.
status-done-data-edit-applied = Applied the data change.
status-done-replaced = { $count ->
    [one] Replaced 1 match.
   *[other] Replaced { $count } matches.
}
status-done-pasted = Pasted.
status-done-filled = Filled the cells.
status-done-rows-inserted = { $count ->
    [one] Inserted 1 row.
   *[other] Inserted { $count } rows.
}
status-done-columns-inserted = { $count ->
    [one] Inserted 1 column.
   *[other] Inserted { $count } columns.
}
status-done-rows-deleted = { $count ->
    [one] Deleted 1 row.
   *[other] Deleted { $count } rows.
}
status-done-columns-deleted = { $count ->
    [one] Deleted 1 column.
   *[other] Deleted { $count } columns.
}
status-done-rows-duplicated = { $count ->
    [one] Duplicated 1 row.
   *[other] Duplicated { $count } rows.
}
status-done-columns-duplicated = { $count ->
    [one] Duplicated 1 column.
   *[other] Duplicated { $count } columns.
}
status-done-rows-moved = { $count ->
    [one] Moved 1 row.
   *[other] Moved { $count } rows.
}
status-done-columns-moved = { $count ->
    [one] Moved 1 column.
   *[other] Moved { $count } columns.
}
status-done-table-added = Added a table.
status-done-table-duplicated = Duplicated the table.
status-done-table-deleted = Deleted the table.
status-done-table-renamed = Renamed the table.
status-done-alignment-changed = Changed the column alignment.
