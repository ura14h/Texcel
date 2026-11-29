//! The match list of the Find window and the change list of Replace All. Each row names the
//! cell as `Table!B3` and shows its text with the matched part marked.

use super::*;

/// Height of one list row.
const ROW_HEIGHT: f32 = 22.0;
/// Bytes of cell text a row shows.
const ROW_TEXT_BYTES: usize = 120;

/// Draws the matches; clicking one returns its index. A list made for other conditions or
/// another version is dimmed, and clicking it searches again.
pub(super) fn draw_search_hits(
    ui: &mut egui::Ui,
    results: &SearchResults,
    dialog: &SearchDialogState,
    table_names: &BTreeMap<u64, String>,
    current: bool,
) -> Option<usize> {
    let pattern = match_pattern(dialog);
    let mut chosen = None;
    if !current {
        ui.multiply_opacity(0.5);
    }
    // The list keeps the window's width; shrinking to the rows on screen would move its scroll
    // bar sideways as it scrolls past longer or shorter rows.
    egui::ScrollArea::vertical()
        .id_salt(("search_hits", dialog.document_id))
        .auto_shrink([false, false])
        .max_height(list_height(ui))
        .show_rows(ui, ROW_HEIGHT, results.hits.len(), |ui, rows| {
            for index in rows {
                let hit = &results.hits[index];
                let mut job = hit_name_job(ui, hit, table_names);
                append_marked(ui, &mut job, &hit.searched_text, pattern.as_ref());
                // Display text that differs from the cell's input also shows the input.
                if hit.result_state.is_some() && hit.searched_text != hit.source_text {
                    append_plain(
                        ui,
                        &mut job,
                        &format!("  ({})", text_preview(&hit.source_text, ROW_TEXT_BYTES)),
                        ui.visuals().weak_text_color(),
                    );
                }
                let selected = current && dialog.current == Some(index);
                let row = ui.add(
                    egui::Button::selectable(selected, job)
                        .min_size(egui::vec2(ui.available_width(), ROW_HEIGHT))
                        .truncate(),
                );
                let row = if current {
                    row
                } else {
                    row.on_hover_text(text(
                        crate::i18n::context_language(ui.ctx()),
                        "dialog-search-recheck",
                    ))
                };
                if row.clicked() {
                    chosen = Some(index);
                }
            }
        });
    chosen
}

/// Draws the changes Replace All will make, with its Apply and Cancel buttons below them.
/// Returns which of the two was clicked.
pub(super) fn draw_replace_preview(
    ui: &mut egui::Ui,
    preview: &SearchResults,
    dialog: &SearchDialogState,
    table_names: &BTreeMap<u64, String>,
    language: Language,
) -> (bool, bool) {
    if dialog.representation == crate::structure::SearchRepresentation::Display {
        ui.colored_label(
            ui.visuals().error_fg_color,
            text(language, "dialog-search-result-warning"),
        );
    }
    if preview.truncated {
        visual::caption(ui, &text(language, "dialog-replace-all-list-limit"));
    }
    let pattern = match_pattern(dialog);
    // The buttons are laid out first from the window's lower edge, at whatever height they
    // take, and the list fills exactly what is left above them. The content then never ends
    // below the window, so the window never grows to fit it.
    let responses = ui
        .with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let responses = visual::dialog_actions(
                ui,
                0.0,
                &[
                    visual::DialogAction::default_action(
                        text(language, "dialog-replace-apply"),
                        preview.prepared.is_some(),
                    ),
                    visual::DialogAction::cancel(text(language, "action-cancel")),
                ],
            );
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("replace_preview", dialog.document_id))
                    .auto_shrink([false, false])
                    .max_height(list_height(ui))
                    .show_rows(ui, ROW_HEIGHT, preview.hits.len(), |ui, rows| {
                        for index in rows {
                            let hit = &preview.hits[index];
                            let mut job = hit_name_job(ui, hit, table_names);
                            append_marked(ui, &mut job, &hit.searched_text, pattern.as_ref());
                            if let Some(replacement) = hit.replacement_text.as_ref() {
                                append_plain(
                                    ui,
                                    &mut job,
                                    &format!("  →  {}", text_preview(replacement, ROW_TEXT_BYTES)),
                                    ui.visuals().strong_text_color(),
                                );
                            }
                            full_width_row(ui, job);
                        }
                    });
            });
            responses
        })
        .inner;
    let clicked = responses.iter().position(egui::Response::clicked);
    (clicked == Some(0), clicked == Some(1))
}

/// Height of a list that ends the search window's content: the rest of the window, whose
/// height the user sets by dragging its edge and egui keeps on the screen. At least a few
/// rows show.
fn list_height(ui: &egui::Ui) -> f32 {
    ui.available_height().max(ROW_HEIGHT * 3.0)
}

/// Draws one list row across the whole list, its text from the left edge and cut to one line,
/// so the list's width never follows the text of the rows on screen.
fn full_width_row(ui: &mut egui::Ui, mut job: egui::text::LayoutJob) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let text = job.text.clone();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter_at(rect).galley(
        egui::pos2(rect.left(), top),
        galley,
        ui.visuals().text_color(),
    );
}

/// The pattern the matches were found with, for marking them; none when it does not build.
fn match_pattern(dialog: &SearchDialogState) -> Option<regex::Regex> {
    crate::structure::search_pattern_for(
        &dialog.query,
        dialog.regular_expression,
        dialog.whole_cell,
        dialog.case_sensitive,
    )
    .ok()
}

/// Starts a row with the cell's name, `Table!B3`, followed by a gap.
fn hit_name_job(
    ui: &egui::Ui,
    hit: &crate::structure::SearchHit,
    table_names: &BTreeMap<u64, String>,
) -> egui::text::LayoutJob {
    let name = table_names.get(&hit.table_id).map_or("?", String::as_str);
    let mut job = egui::text::LayoutJob::default();
    append_plain(
        ui,
        &mut job,
        &format!("{name}!{}  ", cell_coordinate(hit.address)),
        ui.visuals().weak_text_color(),
    );
    job
}

/// Adds text in one colour.
fn append_plain(ui: &egui::Ui, job: &mut egui::text::LayoutJob, text: &str, color: Color32) {
    job.append(
        text,
        0.0,
        egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), color),
    );
}

/// Adds a cell's text with each match on an amber background, which stays visible on the
/// selected row's blue.
fn append_marked(
    ui: &egui::Ui,
    job: &mut egui::text::LayoutJob,
    text: &str,
    pattern: Option<&regex::Regex>,
) {
    let text = text_preview(text, ROW_TEXT_BYTES).replace(['\n', '\r'], " ");
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    let marked = egui::TextFormat {
        background: ui.visuals().warn_fg_color.gamma_multiply(0.35),
        ..egui::TextFormat::simple(font.clone(), ui.visuals().strong_text_color())
    };
    let mut written = 0;
    for found in pattern
        .into_iter()
        .flat_map(|pattern| pattern.find_iter(&text))
        .filter(|found| !found.is_empty())
    {
        job.append(
            &text[written..found.start()],
            0.0,
            egui::TextFormat::simple(font.clone(), color),
        );
        job.append(found.as_str(), 0.0, marked.clone());
        written = found.end();
    }
    job.append(&text[written..], 0.0, egui::TextFormat::simple(font, color));
}
