use super::*;

impl TexcelApp {
    // Apply a row or column visibility, size, or freeze action.
    pub(super) fn apply_layout_action(&mut self, action: LayoutAction, ctx: &egui::Context) {
        if self.edit.is_editing() {
            self.commit_edit(None);
        }
        let Some((document_id, table_id, active_cell, has_disjoint_ranges)) =
            self.workspace.active_document().and_then(|document| {
                let table = document.active_table()?;
                let view = document.view(table.id)?;
                Some((
                    document.id,
                    table.id,
                    view.active_cell(),
                    !view.additional_selections.is_empty(),
                ))
            })
        else {
            return;
        };
        if has_disjoint_ranges
            && !matches!(
                action,
                LayoutAction::Unfreeze | LayoutAction::AutoFitAllColumns
            )
        {
            self.status = Some(Message::new("status-single-range-required"));
            return;
        }
        if self.pending_structures.contains_key(&document_id)
            || self.pending_history_restores.contains_key(&document_id)
        {
            self.status = Some(Message::new(
                "status-finish-row-column-preparation-before-layout-change",
            ));
            return;
        }
        match action {
            LayoutAction::EditColumnWidth => {
                self.begin_layout_dialog(document_id, table_id, active_cell);
                return;
            }
            LayoutAction::AutoFitAllColumns => {
                self.request_all_columns_auto_fit(ctx, document_id, table_id);
                return;
            }
            LayoutAction::FreezeCells
            | LayoutAction::FreezeRows
            | LayoutAction::FreezeColumns
            | LayoutAction::Unfreeze => {}
        }
        let address = active_cell;
        let values = self
            .workspace
            .documents
            .get(&document_id)
            .and_then(|document| {
                let layout = &document.view(table_id)?.layout;
                let values = match action {
                    // Rows above and columns left of the selection, both through it.
                    LayoutAction::FreezeCells => vec![(
                        LayoutTarget::Freeze,
                        LayoutValue::Freeze(FrozenPanes {
                            rows: address.row.saturating_add(1),
                            columns: address.column.saturating_add(1),
                        }),
                    )],
                    LayoutAction::FreezeRows => {
                        let frozen = layout.frozen();
                        vec![(
                            LayoutTarget::Freeze,
                            LayoutValue::Freeze(FrozenPanes {
                                rows: address.row.saturating_add(1),
                                columns: frozen.columns,
                            }),
                        )]
                    }
                    LayoutAction::FreezeColumns => {
                        let frozen = layout.frozen();
                        vec![(
                            LayoutTarget::Freeze,
                            LayoutValue::Freeze(FrozenPanes {
                                rows: frozen.rows,
                                columns: address.column.saturating_add(1),
                            }),
                        )]
                    }
                    LayoutAction::Unfreeze => vec![(
                        LayoutTarget::Freeze,
                        LayoutValue::Freeze(FrozenPanes::default()),
                    )],
                    LayoutAction::EditColumnWidth | LayoutAction::AutoFitAllColumns => Vec::new(),
                };
                Some(values)
            })
            .unwrap_or_default();
        let changed = self.apply_layout_values(document_id, table_id, values);
        match changed {
            Ok(false) => self.status = Some(Message::new("status-layout-unchanged")),
            Ok(true) => {
                self.normalize_selection_for_layout(document_id, table_id);
                self.schedule_calculation(document_id);
            }
            Err(error) => self.status = Some(error),
        }
    }

    // Open a dialog to edit the active column width.
    pub(super) fn begin_layout_dialog(
        &mut self,
        document_id: DocumentId,
        table_id: u64,
        address: CellAddress,
    ) {
        let Some(layout) = self
            .workspace
            .documents
            .get(&document_id)
            .and_then(|document| document.view(table_id))
            .map(|view| &view.layout)
        else {
            return;
        };
        let value = super::layout_dialog::format_column_width(
            layout
                .column(address.column)
                .and_then(|column| column.width)
                .unwrap_or_else(|| {
                    crate::document::column_width_units_for_pixels(
                        crate::document::DEFAULT_COLUMN_WIDTH_PIXELS,
                        self.grid_character_width,
                    )
                }),
        );
        self.layout_dialog = Some(LayoutDialogState {
            document_id,
            table_id,
            address,
            value,
            focus_input: true,
        });
    }
}
