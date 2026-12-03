use super::*;

/// Draws the sort key rows. Each column is chosen from the table's saved range, named by its
/// first row when that row is the header.
pub(super) fn draw_sort_keys(
    ui: &mut egui::Ui,
    language: crate::i18n::Language,
    sort_keys: &mut Vec<SortKeyEditor>,
    headers: &[String],
    header_row: bool,
) {
    let column_label = |column: usize| {
        let name = column_name(column);
        match headers.get(column) {
            Some(header) if header_row && !header.is_empty() => {
                Message::new("dialog-sort-column-with-header")
                    .with_text("column", &name)
                    .with_text("header", header)
                    .resolve(language)
            }
            _ => name,
        }
    };
    let mut remove_index = None;
    let sort_key_count = sort_keys.len();
    for (index, key) in sort_keys.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                Message::new("dialog-sort-key-order")
                    .with_number("order", (index + 1) as i64)
                    .resolve(language),
            );
            egui::ComboBox::from_id_salt(("sort_column", index))
                .selected_text(column_label(key.column))
                .width(SORT_COLUMN_WIDTH)
                .show_ui(ui, |ui| {
                    visual::prepare_context_menu(ui);
                    // A wide table has many columns: only the rows in view are drawn.
                    let row_height = ui.spacing().interact_size.y;
                    egui::ScrollArea::vertical()
                        .id_salt(("sort_column_rows", index))
                        .max_height(SORT_COLUMN_LIST_HEIGHT)
                        .show_rows(ui, row_height, headers.len().max(1), |ui, rows| {
                            for column in rows {
                                ui.selectable_value(&mut key.column, column, column_label(column));
                            }
                        });
                });
            egui::ComboBox::from_id_salt(("sort_kind", index))
                .selected_text(match key.kind {
                    crate::structure::SortValueKind::Text => text(language, "dialog-text"),
                    crate::structure::SortValueKind::Number => text(language, "dialog-number"),
                    crate::structure::SortValueKind::Date => {
                        text(language, "dialog-sort-date-label")
                    }
                })
                .show_ui(ui, |ui| {
                    visual::prepare_context_menu(ui);
                    ui.selectable_value(
                        &mut key.kind,
                        crate::structure::SortValueKind::Text,
                        text(language, "dialog-text"),
                    );
                    ui.selectable_value(
                        &mut key.kind,
                        crate::structure::SortValueKind::Number,
                        text(language, "dialog-number"),
                    );
                    ui.selectable_value(
                        &mut key.kind,
                        crate::structure::SortValueKind::Date,
                        text(language, "dialog-sort-date-label"),
                    );
                });
            // The order is one of two choices side by side, ascending first.
            ui.radio_value(
                &mut key.descending,
                false,
                text(language, "dialog-sort-ascending"),
            );
            ui.radio_value(
                &mut key.descending,
                true,
                text(language, "dialog-sort-descending"),
            );
            if sort_key_count > 1 && ui.small_button("−").clicked() {
                remove_index = Some(index);
            }
        });
    }
    if let Some(index) = remove_index {
        sort_keys.remove(index);
    }
    if sort_keys.len() < 8 && ui.button(text(language, "dialog-sort-add-key")).clicked() {
        sort_keys.push(SortKeyEditor {
            column: sort_keys.last().map_or(0, |key| key.column),
            kind: crate::structure::SortValueKind::Text,
            descending: false,
        });
    }
}

/// The width of the sort column list, enough for a column name and a short header.
const SORT_COLUMN_WIDTH: f32 = 180.0;
/// The open sort column list's height before it scrolls.
const SORT_COLUMN_LIST_HEIGHT: f32 = 240.0;
