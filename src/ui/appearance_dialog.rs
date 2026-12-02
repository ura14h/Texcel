use super::*;
mod pages;
mod widgets;

use pages::*;
use widgets::*;
pub(in crate::ui) use widgets::{compact_choices, settings_row};

const SETTINGS_MAX_WIDTH: f32 = 680.0;
const SETTINGS_CONTROL_WIDTH: f32 = 360.0;

impl TexcelApp {
    /// Shows the app preferences as one page with a fixed close row.
    pub(super) fn draw_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.settings_window_open {
            return;
        }
        self.poll_font_family_names(ctx);
        let before_font = self.sheet_font.clone();
        let before_font_size = self.sheet_font_points;
        let before_theme = self.theme;
        let before_language = self.language_choice;
        let before_invisibles = self.show_invisibles;
        let before_minimap = self.minimap_width;
        let mut next_font_size = self.sheet_font_points;
        let language = self.language;
        let content = ctx.content_rect();
        let max_width = (content.width() - 56.0).clamp(180.0, SETTINGS_MAX_WIDTH);
        // Leave room for the centered modal frame in shorter native windows.
        let max_height = (content.height() - visual::DIALOG_MARGIN * 2.0).max(180.0);
        let mut close_requested = false;
        let mut reset_requested = false;
        let modal_id = Id::unique("texcel_appearance_settings");
        let close_key =
            self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Escape, self.edit.composing);

        egui::Modal::new(modal_id).show(ctx, |ui| {
            // Modal frame and inner inset add forty points beyond this content width.
            ui.set_min_width((max_width.min(480.0) - 40.0).max(120.0));
            ui.set_max_width((max_width - 40.0).max(120.0));
            ui.set_min_height(max_height.min(320.0));
            ui.set_max_height(max_height);
            visual::dialog_surface(ui, |ui| {
                visual::prepare_dialog_body(ui);
                visual::dialog_title(ui, &text(language, "settings-title"));
                visual::group_gap(ui);
                let footer_height = visual::BUTTON_HEIGHT + visual::SPACE_8;
                let body_height = (ui.available_height() - footer_height).max(80.0);
                ui.spacing_mut().scroll.floating = false;
                ui.spacing_mut().scroll.bar_width = 6.0;
                egui::ScrollArea::vertical()
                    .id_salt("texcel_settings_body")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .max_height(body_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        draw_appearance_page(
                            ui,
                            LanguageControls {
                                current: language,
                                selected: &mut self.language_choice,
                            },
                            SheetFontControls {
                                selected: &mut self.sheet_font,
                                families: self.font_family_names.as_deref(),
                            },
                            &mut self.theme,
                            DisplayControls {
                                sheet_font_points: &mut next_font_size,
                                show_invisibles: &mut self.show_invisibles,
                                minimap_width: &mut self.minimap_width,
                            },
                        );
                    });
                ui.separator();
                // The reset choice sits at the left end, away from Close.
                let responses = visual::dialog_actions(
                    ui,
                    112.0,
                    &[
                        visual::DialogAction::cancel(text(language, "action-close")),
                        visual::DialogAction::start(text(language, "settings-reset-defaults")),
                    ],
                );
                close_requested |= responses[0].clicked();
                reset_requested |= responses[1].clicked();
            });
        });

        // Restore every choice on this page to the app's built-in defaults.
        if reset_requested {
            let defaults = crate::settings::AppPreferences::default();
            self.language_choice = defaults.language;
            self.theme = defaults.theme;
            self.sheet_font = defaults.sheet_font;
            next_font_size = defaults.sheet_font_points;
            self.show_invisibles = defaults.show_invisibles;
            self.minimap_width = defaults.minimap_width;
        }
        close_requested |= close_key;
        self.settings_window_open = !close_requested;
        if (next_font_size - before_font_size).abs() > 0.001 {
            self.set_sheet_font_points(ctx, next_font_size);
        }
        if self.sheet_font != before_font {
            self.mark_app_preference_change(AppPreferenceField::SheetFont);
        }
        if self.theme != before_theme {
            self.mark_app_preference_change(AppPreferenceField::Theme);
        }
        if self.language_choice != before_language {
            self.language = crate::i18n::resolve_language(self.language_choice);
            self.mark_app_preference_change(AppPreferenceField::Language);
            ctx.request_repaint();
        }
        if self.show_invisibles != before_invisibles {
            self.mark_app_preference_change(AppPreferenceField::ShowInvisibles);
        }
        if self.minimap_width != before_minimap {
            self.mark_app_preference_change(AppPreferenceField::MinimapWidth);
        }
        self.apply_appearance(ctx);
        let other_appearance_changed = self.sheet_font != before_font
            || self.theme != before_theme
            || self.language_choice != before_language
            || self.show_invisibles != before_invisibles;
        if other_appearance_changed && (next_font_size - before_font_size).abs() <= 0.001 {
            self.invalidate_shared_window_appearance(ctx);
        }
    }
}
