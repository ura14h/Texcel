//! The Find and Replace windows. They are modeless: drawn over the sheet of their own
//! document window without dimming it, so the sheet stays usable and its selection shows the
//! match moved to. Their text fields own typed keys like the name box does.

use super::*;

/// Width of the field labels at the left of the window.
const SEARCH_LABEL_WIDTH: f32 = 96.0;

/// What the user asked the window for this frame.
#[derive(Default)]
struct SearchWindowInput {
    step: Option<SearchStep>,
    move_to: Option<usize>,
    apply_replace_all: bool,
    cancel_replace_all: bool,
    close: bool,
}

impl TexcelApp {
    /// Draws this window's Find or Replace window and runs what was asked of it.
    pub(super) fn draw_search_dialog(&mut self, ctx: &egui::Context) {
        let Some(document) = self.search_dialog.as_ref().and_then(|dialog| {
            self.workspace
                .active_document()
                .filter(|document| document.id == dialog.document_id)
        }) else {
            // The window belongs to a document; without it shown here it closes.
            if self.search_dialog.is_some() {
                self.close_search_dialog();
            }
            return;
        };
        let active_table = document.active_table;
        let table_names = document
            .tables
            .iter()
            .map(|table| (table.id, table.name.clone()))
            .collect::<BTreeMap<_, _>>();
        if let Some(dialog) = self.search_dialog.as_mut() {
            // The selection and table scopes follow the table shown.
            dialog.table_id = active_table;
        }
        self.drop_stale_replace_preview();
        let results_current = self.search_results_are_current();
        let pending = self
            .search_dialog
            .as_ref()
            .is_some_and(|dialog| self.pending_searches.contains_key(&dialog.document_id));
        let ime_owns_keys = self.modal_ime_composition.is_some()
            || ctx.input(|input| {
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Ime(_)))
            });
        let language = self.language;
        let Some(mut dialog) = self.search_dialog.take() else {
            return;
        };
        let mut input = SearchWindowInput::default();
        let mut open = true;
        let content = ctx.content_rect();
        // With a list shown, the window can be made taller to show more of it; without one
        // it follows its content, so it shrinks back when the list goes away.
        let list_shown = match dialog.kind {
            SearchDialogKind::Find => dialog.list_visible && dialog.results.is_some(),
            SearchDialogKind::Replace => dialog.replace_preview.is_some(),
        };
        let title = text(
            language,
            match dialog.kind {
                SearchDialogKind::Find => "dialog-find-title",
                SearchDialogKind::Replace => "dialog-replace-title",
            },
        );
        egui::Window::new(title)
            .id(Id::unique(egui::IdSalt::new((
                "texcel_search_window",
                dialog.document_id,
            ))))
            .open(&mut open)
            .collapsible(false)
            .resizable([false, list_shown])
            .default_width(460.0)
            // The height a list first gets; egui keeps the window on the screen and remembers
            // the height the user drags it to.
            .default_height(560.0)
            .default_pos(egui::pos2(
                (content.right() - 480.0).max(content.left() + 16.0),
                content.top() + 96.0,
            ))
            .constrain(true)
            .show(ctx, |ui| {
                // The same inset as the other dialogs: egui's six-point window frame plus the
                // shared dialog surface.
                visual::dialog_surface(ui, |ui| {
                    draw_search_fields(ui, &mut dialog, language, ime_owns_keys, &mut input);
                    draw_search_options(ui, &mut dialog, language);
                    ui.add_space(visual::SPACE_8);
                    draw_search_buttons(ui, &dialog, language, pending, &mut input);
                    if let Some(message) = dialog.message.as_ref() {
                        ui.label(message.resolve(language));
                    }
                    // The match list belongs to Find; Replace shows its changes instead.
                    if dialog.kind == SearchDialogKind::Find
                        && dialog.list_visible
                        && let Some(results) = dialog.results.as_ref()
                    {
                        ui.separator();
                        if let Some(index) = super::search_list::draw_search_hits(
                            ui,
                            results,
                            &dialog,
                            &table_names,
                            results_current,
                        ) {
                            input.move_to = Some(index);
                        }
                    }
                    if dialog.kind == SearchDialogKind::Replace
                        && let Some(preview) = dialog.replace_preview.as_ref()
                    {
                        ui.separator();
                        let (apply, cancel) = super::search_list::draw_replace_preview(
                            ui,
                            preview,
                            &dialog,
                            &table_names,
                            language,
                        );
                        input.apply_replace_all = apply;
                        input.cancel_replace_all = cancel;
                    }
                });
            });
        if !open {
            input.close = true;
        }
        self.search_dialog = Some(dialog);
        self.run_search_window_input(input, results_current);
    }

    /// Does what the window was asked this frame.
    fn run_search_window_input(&mut self, input: SearchWindowInput, results_current: bool) {
        if input.close {
            self.close_search_dialog();
            return;
        }
        if input.cancel_replace_all
            && let Some(dialog) = self.search_dialog.as_mut()
        {
            dialog.replace_preview = None;
            dialog.message = None;
        }
        if input.apply_replace_all
            && let Some(preview) = self
                .search_dialog
                .as_mut()
                .and_then(|dialog| dialog.replace_preview.take())
        {
            self.apply_search_results(preview);
        }
        if let Some(index) = input.move_to {
            // A list made for other conditions or another version is searched again first.
            if results_current {
                self.move_to_search_hit(index);
            } else {
                self.run_search_step(SearchStep::List);
            }
        }
        if let Some(step) = input.step {
            self.run_search_step(step);
        }
    }

    /// Drops a Replace All preview once the document or the conditions it was made for
    /// changed, so a stale replacement can never be applied.
    fn drop_stale_replace_preview(&mut self) {
        let Some(dialog) = self.search_dialog.as_ref() else {
            return;
        };
        let Some(preview) = dialog.replace_preview.as_ref() else {
            return;
        };
        let current = preview.replacement.as_ref() == Some(&dialog.replacement)
            && self
                .workspace
                .documents
                .get(&dialog.document_id)
                .and_then(|document| search_job_key(document, dialog))
                .as_ref()
                == Some(&preview.key);
        if !current && let Some(dialog) = self.search_dialog.as_mut() {
            dialog.replace_preview = None;
            dialog.message = Some(Message::new("dialog-search-recheck"));
        }
    }
}

/// Draws the search text field, and the replacement field in the Replace window. Enter finds
/// the next match and Shift+Enter the previous one; Escape closes the window. None of these
/// keys act while an input method is composing.
fn draw_search_fields(
    ui: &mut egui::Ui,
    dialog: &mut SearchDialogState,
    language: Language,
    ime_owns_keys: bool,
    input: &mut SearchWindowInput,
) {
    let mut field_focused = false;
    ui.horizontal(|ui| {
        search_label(ui, text(language, "dialog-search"));
        let query_id = Id::unique(egui::IdSalt::new(("search_query", dialog.document_id)));
        let query = ui.add_sized(
            [ui.available_width(), visual::BUTTON_HEIGHT],
            egui::TextEdit::singleline(&mut dialog.query)
                .id(query_id)
                .return_key(None),
        );
        if dialog.focus_query {
            query.request_focus();
            dialog.focus_query = false;
        }
        // A text field gives up its focus on Escape itself, so a field that lost it this
        // frame still counts.
        field_focused |= query.has_focus() || query.lost_focus();
    });
    if dialog.kind == SearchDialogKind::Replace {
        ui.horizontal(|ui| {
            search_label(ui, text(language, "dialog-search-replacement"));
            let replacement = ui.add_sized(
                [ui.available_width(), visual::BUTTON_HEIGHT],
                egui::TextEdit::singleline(&mut dialog.replacement)
                    .id(Id::unique(egui::IdSalt::new((
                        "search_replacement",
                        dialog.document_id,
                    ))))
                    .return_key(None),
            );
            field_focused |= replacement.has_focus() || replacement.lost_focus();
        });
    }
    if field_focused && !ime_owns_keys {
        ui.input_mut(|keys| {
            if keys.consume_key(egui::Modifiers::SHIFT, Key::Enter) {
                input.step = Some(SearchStep::Previous);
            } else if keys.consume_key(egui::Modifiers::NONE, Key::Enter) {
                input.step = Some(SearchStep::Next);
            } else if keys.consume_key(egui::Modifiers::NONE, Key::Escape) {
                input.close = true;
            }
        });
    }
}

/// Draws where to search, what to search, and how to match.
fn draw_search_options(ui: &mut egui::Ui, dialog: &mut SearchDialogState, language: Language) {
    ui.horizontal(|ui| {
        search_label(ui, String::new());
        let scope_name = |scope| {
            text(
                language,
                match scope {
                    SearchScope::Selection => "dialog-search-scope-selection",
                    SearchScope::Table => "dialog-search-scope-table",
                    SearchScope::Document => "dialog-search-scope-document",
                },
            )
        };
        egui::ComboBox::from_id_salt(("search_scope", dialog.document_id))
            .selected_text(scope_name(dialog.scope))
            .show_ui(ui, |ui| {
                visual::prepare_context_menu(ui);
                for scope in [
                    SearchScope::Selection,
                    SearchScope::Table,
                    SearchScope::Document,
                ] {
                    ui.selectable_value(&mut dialog.scope, scope, scope_name(scope));
                }
            });
        let representation_name = |representation| {
            text(
                language,
                match representation {
                    crate::structure::SearchRepresentation::Source => "dialog-search-source-result",
                    crate::structure::SearchRepresentation::Display => {
                        "dialog-search-display-result"
                    }
                },
            )
        };
        egui::ComboBox::from_id_salt(("search_representation", dialog.document_id))
            .selected_text(representation_name(dialog.representation))
            .show_ui(ui, |ui| {
                visual::prepare_context_menu(ui);
                for representation in [
                    crate::structure::SearchRepresentation::Source,
                    crate::structure::SearchRepresentation::Display,
                ] {
                    ui.selectable_value(
                        &mut dialog.representation,
                        representation,
                        representation_name(representation),
                    );
                }
            });
    });
    ui.horizontal(|ui| {
        search_label(ui, String::new());
        ui.checkbox(&mut dialog.whole_cell, text(language, "dialog-exact-match"));
        ui.checkbox(
            &mut dialog.case_sensitive,
            text(language, "dialog-case-sensitive"),
        );
        ui.checkbox(
            &mut dialog.regular_expression,
            text(language, "dialog-regex"),
        );
    });
    if dialog.representation == crate::structure::SearchRepresentation::Display {
        visual::caption(ui, &text(language, "dialog-search-formula-note"));
    }
}

/// Draws the step buttons by the platform's button rule; Find Next, what Enter does, is the
/// default action.
fn draw_search_buttons(
    ui: &mut egui::Ui,
    dialog: &SearchDialogState,
    language: Language,
    pending: bool,
    input: &mut SearchWindowInput,
) {
    let ready = !pending && !dialog.query.is_empty();
    let steps: [(&str, SearchStep); 3] = match dialog.kind {
        SearchDialogKind::Find => [
            ("dialog-find-next", SearchStep::Next),
            ("dialog-find-previous", SearchStep::Previous),
            ("dialog-find-all", SearchStep::List),
        ],
        SearchDialogKind::Replace => [
            ("dialog-find-next", SearchStep::Next),
            ("dialog-replace-one", SearchStep::ReplaceOne),
            ("dialog-replace-all", SearchStep::ReplaceAll),
        ],
    };
    let actions = steps.map(|(key, step)| {
        if step == SearchStep::Next {
            visual::DialogAction::default_action(text(language, key), ready)
        } else {
            visual::DialogAction::other(text(language, key), ready)
        }
    });
    let responses = visual::dialog_actions(ui, 0.0, &actions);
    if let Some(index) = responses.iter().position(egui::Response::clicked) {
        input.step = Some(steps[index].1);
    }
}

/// Places a field label at the left edge of its row.
fn search_label(ui: &mut egui::Ui, label: String) {
    ui.allocate_ui_with_layout(
        egui::vec2(SEARCH_LABEL_WIDTH, visual::BUTTON_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(SEARCH_LABEL_WIDTH);
            ui.set_max_width(SEARCH_LABEL_WIDTH);
            ui.add(egui::Label::new(label).halign(egui::Align::Min));
        },
    );
}

#[cfg(test)]
#[path = "search_dialog_test.rs"]
mod tests;
