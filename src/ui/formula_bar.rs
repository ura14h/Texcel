use super::commands::{AppCommand, InputOwner};
use super::*;

impl TexcelApp {
    /// Keeps the selected cell address beside its editable source text.
    pub(super) fn draw_formula_bar(&mut self, ui: &mut egui::Ui, navigation_blocked: bool) {
        // The bar's text uses the sheet font and size; a large size makes the bar taller.
        let bar_font = self.active_formula_bar_font();
        let bar_height = formula_bar_height(ui, &bar_font);
        let Some((
            document_id,
            table_id,
            address,
            selection,
            has_multiple_ranges,
            markdown,
            source_preview,
        )) = self.workspace.active_document().and_then(|document| {
            let table = document.active_table()?;
            let view = document.view(table.id)?;
            let address = view.active_cell();
            let input = table.cell(address).map(|cell| &cell.input);
            let mut source =
                input.map_or_else(|| std::borrow::Cow::Borrowed(""), cell_input_source);
            // Live editing of a Markdown cell shows the text as its editor will.
            let live_markdown = document.display_mode == crate::document::DocumentDisplayMode::Live
                && matches!(
                    document.source.as_deref(),
                    Some(SourceDocument::Markdown(_))
                );
            let markdown = matches!(
                document.source.as_deref(),
                Some(SourceDocument::Markdown(_))
            );
            let formula = source.starts_with('=') && !table.is_string_cell(address);
            // Formulas are never formatted, so they show as typed.
            let mut styles = None;
            if live_markdown
                && matches!(input, Some(CellInput::Text(_)))
                && !formula
                && source.len() <= MAX_GRID_TEXT_BYTES
                && let Some(rich) = crate::markdown_adapter::RichText::parse_cell_source(&source)
            {
                source = std::borrow::Cow::Owned(rich.text);
                styles = Some(rich.styles);
            }
            let markdown_source = markdown && styles.is_none() && !formula;
            Some((
                document.id,
                table.id,
                address,
                view.selection,
                !view.additional_selections.is_empty(),
                markdown,
                FormulaBarPreview::new(
                    &source,
                    styles.as_deref(),
                    markdown_source,
                    bar_font.clone(),
                ),
            ))
        })
        else {
            return;
        };
        let is_editing_bar = self.edit.target == Some(crate::document::EditTarget::FormulaBar);
        let is_editing_cell = self.edit.target == Some(crate::document::EditTarget::Cell);
        if is_editing_bar {
            self.grid_focused = false;
        }
        let preview = if self.edit.is_editing() {
            let rich = self.edit.rich.as_ref();
            let formula = self.edit.buffer.starts_with('=') && !self.edit.string_cell;
            FormulaBarPreview::new(
                self.edit.editor_text(),
                rich.map(|rich| rich.text.styles.as_slice()),
                markdown && rich.is_none() && !formula,
                bar_font.clone(),
            )
        } else {
            source_preview
        };
        let mut navigation_request = None;
        let mut begin_formula_edit = false;
        let mut switch_to_formula_bar = false;
        let mut formula_click_cursor = None;
        let mut bar_action = None;
        let mut text_menu_command = None;
        let name_box_id = name_box_id(document_id);
        let edit_ctx = ui.ctx().clone();
        egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .inner_margin(egui::Margin::same(CHROME_EDGE_INSET))
            .show(ui, |ui| {
                let row_size = Vec2::new(ui.available_width(), bar_height);
                ui.allocate_ui_with_layout(
                    row_size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let name_box_was_focused =
                            ui.memory(|memory| memory.has_focus(name_box_id));
                        // Keep the name box while its real target is opening the shared Edit menu.
                        #[cfg(any(test, not(any(target_os = "macos", target_os = "windows"))))]
                        let preserve_menu_name_box =
                            self.shared_edit_menu_target.is_some_and(|target| {
                                matches!(
                                    target,
                                    SharedEditMenuTarget::NameBox {
                                        document_id: target_document,
                                        table_id: target_table,
                                        ..
                                    } if target_document == document_id && target_table == table_id
                                ) && self.shared_edit_menu_target_is_current(target)
                                    && (egui::Popup::is_any_open(ui.ctx())
                                        || self.preserve_text_input_focus
                                        || ui.input(|input| {
                                            input.pointer.button_down(egui::PointerButton::Primary)
                                        }))
                            });
                        #[cfg(not(any(
                            test,
                            not(any(target_os = "macos", target_os = "windows"))
                        )))]
                        let preserve_menu_name_box = false;
                        if !name_box_was_focused && !preserve_menu_name_box {
                            self.name_box = selection_name(selection);
                        }
                        let name_box_text = self.name_box.clone();
                        let name_box_font = ui.style().text_styles[&egui::TextStyle::Body].clone();
                        let name_box_color = ui.visuals().text_color();
                        let name_box_text_width = ui.fonts_mut(|fonts| {
                            fonts
                                .layout_no_wrap(name_box_text, name_box_font, name_box_color)
                                .size()
                                .x
                        });
                        let name_box_width = (name_box_text_width + 24.0)
                            .clamp(84.0, 180.0)
                            .min(ui.available_width().max(84.0));
                        let enter_pressed = ui.input(|input| input.key_pressed(Key::Enter));
                        let name_box = ui
                            .add_enabled_ui(!navigation_blocked && !self.edit.is_editing(), |ui| {
                                ui.add_sized(
                                    [name_box_width, CHROME_CONTROL_HEIGHT],
                                    egui::TextEdit::singleline(&mut self.name_box)
                                        .id(name_box_id)
                                        .desired_width(name_box_width)
                                        .align(Align2::LEFT_CENTER)
                                        .hint_text("A1:D20"),
                                )
                            })
                            .inner;
                        let name_box_focused = name_box_was_focused || name_box.has_focus();
                        if name_box_focused {
                            self.grid_focused = false;
                            if enter_pressed {
                                navigation_request = Some(self.name_box.clone());
                                self.suppress_grid_keyboard = true;
                                name_box.surrender_focus();
                            }
                        }
                        if !self
                            .workspace
                            .active_document()
                            .and_then(|document| document.view(table_id))
                            .is_none_or(|view| view.additional_selections.is_empty())
                        {
                            let count = self
                                .workspace
                                .active_document()
                                .and_then(|document| document.view(table_id))
                                .map_or(0, |view| view.additional_selections.len() + 1);
                            ui.label(
                                Message::new("formula-selection-range-count")
                                    .with_number("count", count as i64)
                                    .resolve(self.language),
                            );
                        }
                        bar_action = self.draw_formula_bar_actions(
                            ui,
                            navigation_blocked,
                            has_multiple_ranges,
                        );
                        let edit_width = ui.available_width().max(0.0);
                        if is_editing_bar {
                            // A right-click opens the edit menu without moving the caret or selection.
                            let selection_before = (self.edit.anchor_byte, self.edit.cursor_byte);
                            let secondary_press = ui.input(|input| {
                                input.pointer.button_pressed(egui::PointerButton::Secondary)
                                    && !input.pointer.primary_pressed()
                            });
                            // The bar keeps its one-line height; the editor floats over
                            // the sheet from this slot and grows down for more lines.
                            let (slot, _) = ui.allocate_exact_size(
                                Vec2::new(edit_width, bar_height),
                                Sense::hover(),
                            );
                            let editor = editor_id(document_id, self.edit.session_id);
                            let edit = &mut self.edit;
                            let output = egui::Area::new(editor.with("formula_bar_area"))
                                .order(egui::Order::Middle)
                                .fixed_pos(slot.min)
                                .constrain(false)
                                .show(&edit_ctx, |ui| {
                                    ui.set_width(edit_width);
                                    ui.add_enabled_ui(!navigation_blocked, |ui| {
                                        show_bounded_edit_text(
                                            ui,
                                            &edit_ctx,
                                            editor,
                                            edit,
                                            CellEditWidget::FormulaBar {
                                                width: edit_width,
                                                height: bar_height,
                                                markdown,
                                                font: bar_font.clone(),
                                            },
                                        )
                                    })
                                    .inner
                                })
                                .inner;
                            let response = output.response;
                            let mut selection_bytes = output.selection_bytes;
                            if secondary_press && response.hovered() {
                                (self.edit.anchor_byte, self.edit.cursor_byte) = selection_before;
                                self.sync_formula_editor_cursor(&edit_ctx);
                                selection_bytes = Some(
                                    selection_before.0.min(selection_before.1)
                                        ..selection_before.0.max(selection_before.1),
                                );
                            }
                            response.context_menu(|menu| {
                                text_menu_command = formula_bar_text_menu(menu);
                            });
                            self.capture_text_selection(
                                document_id,
                                table_id,
                                address,
                                selection_bytes,
                            );
                            if self.request_editor_focus {
                                // Requesting focus again would interrupt an IME composition.
                                if !response.has_focus() {
                                    response.request_focus();
                                }
                                self.request_editor_focus = false;
                            }
                        } else {
                            let preview_width = edit_width;
                            // Disable the painted preview itself when editing is blocked.
                            let (preview_rect, response) = ui
                                .add_enabled_ui(!navigation_blocked, |ui| {
                                    ui.allocate_exact_size(
                                        Vec2::new(preview_width, bar_height),
                                        Sense::click(),
                                    )
                                })
                                .inner;
                            let preview_painter = ui.painter().with_clip_rect(preview_rect);
                            preview_painter.rect_filled(
                                preview_rect,
                                f32::from(FORMULA_BAR_CORNER_RADIUS),
                                ui.visuals().extreme_bg_color,
                            );
                            preview_painter.rect_stroke(
                                preview_rect,
                                f32::from(FORMULA_BAR_CORNER_RADIUS),
                                Stroke::new(
                                    0.6,
                                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                                ),
                                egui::StrokeKind::Inside,
                            );
                            // Live editing shows the cell's formatting here too.
                            let galley = preview.galley(ui);
                            let galley_pos = preview_rect.left_center()
                                + Vec2::new(8.0, -galley.rect.height() * 0.5);
                            preview_painter.galley(
                                galley_pos,
                                galley.clone(),
                                ui.visuals().text_color(),
                            );
                            paint_strikethroughs(&preview_painter, &galley, galley_pos);
                            paint_text_marks(&preview_painter, &galley, galley_pos);
                            let response = response
                                .on_hover_text(text(self.language, "formula-source-tooltip"));
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    !navigation_blocked,
                                    &preview.plain,
                                )
                            });
                            if response.clicked() && !navigation_blocked {
                                formula_click_cursor = response
                                    .interact_pointer_pos()
                                    .map(|pointer| (pointer, preview_rect, preview.clone()));
                                if has_multiple_ranges {
                                    self.status = Some(Message::new(
                                        "status-cell-edit-single-range-required",
                                    ));
                                } else if is_editing_cell {
                                    switch_to_formula_bar = true;
                                } else {
                                    begin_formula_edit = true;
                                }
                            }
                        }
                    },
                );
            });
        if let Some(action) = bar_action {
            self.apply_formula_bar_action(action, &edit_ctx);
            return;
        }
        if let Some(command) = text_menu_command {
            // Give the editor its focus and the selection egui dropped while the menu had the
            // pointer, so the next frame delivers the text command to the right text.
            let focus = editor_id(document_id, self.edit.session_id);
            edit_ctx.memory_mut(|memory| memory.request_focus(focus));
            self.sync_formula_editor_cursor(&edit_ctx);
            self.dispatch_command(
                command,
                InputOwner::CellEditor,
                navigation_blocked,
                Some(focus),
                &edit_ctx,
            );
            return;
        }
        if switch_to_formula_bar {
            self.edit
                .switch_target(crate::document::EditTarget::FormulaBar);
            self.edit.mode = EditMode::Edit;
            if let Some((pointer, rect, preview)) = formula_click_cursor.as_ref() {
                self.place_formula_bar_caret(ui, *pointer, *rect, preview, &edit_ctx);
            }
            self.request_editor_focus = true;
            self.grid_focused = false;
        }
        if begin_formula_edit
            && let original = self
                .workspace
                .documents
                .get(&document_id)
                .and_then(|document| document.tables.iter().find(|table| table.id == table_id))
                .and_then(|table| table.cell(address))
                .map_or_else(|| CellInput::Empty, |cell| cell.input.clone())
        {
            if self.edit.is_editing() {
                self.edit
                    .switch_target(crate::document::EditTarget::FormulaBar);
            } else {
                self.begin_edit_session(
                    document_id,
                    table_id,
                    address,
                    original,
                    crate::document::EditTarget::FormulaBar,
                );
            }
            if let Some((pointer, rect, preview)) = formula_click_cursor.as_ref() {
                self.place_formula_bar_caret(ui, *pointer, *rect, preview, &edit_ctx);
            }
            self.request_editor_focus = true;
            self.grid_focused = false;
        }
        if let Some(request) = navigation_request {
            if let Some(range) = parse_name_box_range(&request, MAX_ROWS, MAX_COLUMNS) {
                if let Some(document) = self.workspace.active_document_mut()
                    && let Some(view) = document.view_mut(table_id)
                {
                    view.set_selection(range);
                    self.request_grid_focus = true;
                    self.request_scroll_to_selection = true;
                    self.status = None;
                }
            } else {
                self.status = Some(Message::new("status-cell-reference-or-range-required"));
                self.name_box = selection_name(selection);
            }
        }
    }

    /// Places the new formula editor cursor where the painted preview was clicked.
    fn place_formula_bar_caret(
        &mut self,
        ui: &mut egui::Ui,
        pointer: Pos2,
        rect: Rect,
        preview: &FormulaBarPreview,
        ctx: &egui::Context,
    ) {
        let galley = preview.galley(ui);
        let text_origin = Pos2::new(
            rect.left() + 8.0,
            rect.center().y - galley.rect.height() * 0.5,
        );
        let local_pointer = pointer - text_origin + Vec2::new(galley.rect.left(), 0.0);
        let character = galley.cursor_from_pos(local_pointer).index.0;
        let text = self.edit.editor_text();
        let character = character.min(text.chars().count());
        let byte = byte_index_for_char(text, character);
        self.edit.anchor_byte = byte;
        self.edit.cursor_byte = byte;
        self.sync_formula_editor_cursor(ctx);
    }
}

/// The formula bar's one-line text outside its editor, with the cell's live-editing styles.
#[derive(Clone)]
struct FormulaBarPreview {
    /// The start of the editor text, for assistive technology.
    plain: String,
    /// The same text with each line break shown as one `↲`, so characters still line up.
    shown: String,
    styles: Option<Vec<crate::markdown_adapter::RichStyle>>,
    /// Byte ranges of `shown` drawn faint: the `↲` marks and `<br>` tags in Markdown source.
    faint: Vec<std::ops::Range<usize>>,
    /// The sheet font and size the bar draws with.
    font: FontId,
}

impl FormulaBarPreview {
    // Keeps the first part of the text with the styles of its characters. `markdown_source`
    // says the text is a Markdown cell's source, whose `<br>` tags are drawn faint.
    fn new(
        text: &str,
        styles: Option<&[crate::markdown_adapter::RichStyle]>,
        markdown_source: bool,
        font: FontId,
    ) -> Self {
        let plain = text_preview(text, 120).to_owned();
        let count = plain.chars().count();
        let (shown, mut faint) = line_break_markers(&plain);
        if markdown_source {
            faint.extend(crate::markdown_adapter::markdown_break_ranges(&shown));
        }
        Self {
            shown,
            styles: styles.map(|styles| styles.iter().take(count).copied().collect()),
            plain,
            faint,
            font,
        }
    }

    // Lays out the preview text in the formula bar font with its styles.
    fn galley(&self, ui: &egui::Ui) -> std::sync::Arc<egui::Galley> {
        let job = formula_bar_preview_job(
            ui,
            &self.shown,
            StyledText {
                styles: self.styles.as_deref(),
                faint: &self.faint,
            },
            self.font.clone(),
            ui.visuals().text_color(),
        );
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}

/// Shows the standard text editing commands for the formula bar editor; returns the clicked one.
fn formula_bar_text_menu(menu: &mut egui::Ui) -> Option<AppCommand> {
    visual::prepare_context_menu(menu);
    let groups: [&[(&str, AppCommand)]; 3] = [
        &[
            ("top-undo", AppCommand::Undo),
            ("top-redo", AppCommand::Redo),
        ],
        &[
            ("action-cut", AppCommand::CutAs(CopyFormat::DisplayTsv)),
            ("action-copy", AppCommand::CopyAs(CopyFormat::DisplayTsv)),
            (
                "action-paste",
                AppCommand::PasteSystem(PasteOptions::default()),
            ),
        ],
        &[("action-select-all", AppCommand::SelectAll)],
    ];
    let mut chosen = None;
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            menu.separator();
        }
        for (label, command) in group {
            if menu
                .button(crate::i18n::context_text(menu.ctx(), label))
                .clicked()
            {
                chosen = Some(command.clone());
                menu.close();
            }
        }
    }
    chosen
}

#[cfg(test)]
#[path = "formula_bar_test.rs"]
mod tests;
