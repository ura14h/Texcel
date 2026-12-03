use super::*;

impl TexcelApp {
    /// Collects special paste options for one grid paste request.
    pub(super) fn draw_paste_special_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut options) = self.paste_special_dialog.take() else {
            return;
        };
        let mut paste = false;
        let mut close = false;
        let modal_id = Id::unique("paste_special_dialog");
        let paste_key =
            self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Enter, self.edit.composing);
        let close_key =
            self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Escape, self.edit.composing);
        egui::Modal::new(modal_id).show(ctx, |ui| {
            // Wide enough to keep each pair of content choices on one line in English.
            let width = (ctx.content_rect().width() - 40.0).clamp(300.0, 500.0);
            ui.set_min_width(width.min(400.0));
            ui.set_max_width(width);
            visual::dialog_surface(ui, |ui| {
                visual::prepare_dialog_body(ui);
                visual::dialog_title(ui, &text(self.language, "dialog-paste-special-title"));
                visual::group_gap(ui);
                let language = self.language;
                // Same rows and words as Save As and Copy with Options.
                let label_width = appearance_dialog::option_label_width(
                    ui,
                    &[
                        "option-format-label",
                        "option-content-label",
                        "option-layout-label",
                    ]
                    .map(|key| text(language, key)),
                );
                appearance_dialog::option_row(
                    ui,
                    label_width,
                    &text(language, "option-format-label"),
                    |ui| {
                        ui.vertical(|ui| {
                            appearance_dialog::compact_choices(ui);
                            ui.radio_value(
                                &mut options.text_only,
                                false,
                                text(language, "option-paste-source-auto"),
                            );
                            ui.radio_value(
                                &mut options.text_only,
                                true,
                                text(language, "option-paste-source-text-only"),
                            );
                        });
                    },
                );
                appearance_dialog::option_row(
                    ui,
                    label_width,
                    &text(language, "option-content-label"),
                    |ui| {
                        ui.vertical(|ui| {
                            appearance_dialog::compact_choices(ui);
                            ui.horizontal_wrapped(|ui| {
                                ui.radio_value(
                                    &mut options.values_only,
                                    false,
                                    text(language, "option-content-formulas"),
                                );
                                ui.radio_value(
                                    &mut options.values_only,
                                    true,
                                    text(language, "option-content-values"),
                                );
                            });
                            // Plain text has no formatting to keep or remove.
                            ui.add_enabled_ui(!options.text_only, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.radio_value(
                                        &mut options.strip_formatting,
                                        false,
                                        text(language, "option-formatting-keep"),
                                    );
                                    ui.radio_value(
                                        &mut options.strip_formatting,
                                        true,
                                        text(language, "option-formatting-strip"),
                                    );
                                });
                            });
                            if options.text_only && options.values_only {
                                ui.label(
                                    egui::RichText::new(text(
                                        language,
                                        "option-paste-as-string-hint",
                                    ))
                                    .small()
                                    .weak(),
                                );
                            }
                        });
                    },
                );
                appearance_dialog::option_row(
                    ui,
                    label_width,
                    &text(language, "option-layout-label"),
                    |ui| {
                        ui.vertical(|ui| {
                            appearance_dialog::compact_choices(ui);
                            ui.checkbox(
                                &mut options.transpose,
                                text(language, "top-paste-transpose"),
                            );
                            ui.checkbox(
                                &mut options.skip_blank,
                                text(language, "top-paste-skip-blanks"),
                            );
                        });
                    },
                );
                ui.separator();
                let responses = visual::dialog_actions(
                    ui,
                    132.0,
                    &[
                        visual::DialogAction::default_action(
                            text(self.language, "action-paste"),
                            true,
                        ),
                        visual::DialogAction::cancel(text(self.language, "action-cancel")),
                    ],
                );
                paste |= responses[0].clicked();
                close |= responses[1].clicked();
            });
        });
        if paste_key {
            paste = true;
        } else if close_key {
            close = true;
        }
        if !close && !paste {
            self.paste_special_dialog = Some(options);
        } else if paste {
            self.deferred_commands.push(commands::DeferredAppCommand {
                command: commands::AppCommand::PasteSystem(options),
                owner: commands::InputOwner::Grid,
                blocked: false,
                focus: None,
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                native_target: None,
            });
        }
    }
}
