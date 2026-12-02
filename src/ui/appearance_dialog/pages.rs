use super::*;

/// Lets users follow the operating system or choose either supported language.
pub(super) fn language_selector(
    ui: &mut egui::Ui,
    choice: &mut LanguageChoice,
    language: Language,
) {
    let selected = match choice {
        LanguageChoice::System => crate::i18n::Message::new("settings-language-system")
            .with_text(
                "language",
                text(
                    language,
                    match language {
                        Language::English => "settings-language-english",
                        Language::Japanese => "settings-language-japanese",
                    },
                ),
            )
            .resolve(language),
        LanguageChoice::English => text(language, "settings-language-english"),
        LanguageChoice::Japanese => text(language, "settings-language-japanese"),
    };
    egui::ComboBox::from_id_salt("texcel_settings_language")
        .selected_text(selected)
        .width(control_width(ui))
        .show_ui(ui, |ui| {
            visual::prepare_context_menu(ui);
            ui.selectable_value(
                choice,
                LanguageChoice::System,
                text(language, "settings-language-system-name"),
            );
            ui.selectable_value(
                choice,
                LanguageChoice::English,
                text(language, "settings-language-english"),
            );
            ui.selectable_value(
                choice,
                LanguageChoice::Japanese,
                text(language, "settings-language-japanese"),
            );
        })
        .response
        .on_hover_text(text(language, "settings-language-help"));
}

/// Keeps the active language and saved language choice together.
pub(super) struct LanguageControls<'a> {
    pub(super) current: Language,
    pub(super) selected: &'a mut LanguageChoice,
}

/// Editing-display choices edited on the settings page.
pub(super) struct DisplayControls<'a> {
    pub(super) show_invisibles: &'a mut bool,
    pub(super) minimap_width: &'a mut crate::settings::MinimapWidth,
}

/// The sheet's fonts and sizes for live and source editing, and the families offered.
pub(super) struct SheetFontControls<'a> {
    pub(super) live: &'a mut crate::settings::SheetFontChoice,
    pub(super) source: &'a mut crate::settings::SheetFontChoice,
    /// The installed families, sorted; `None` while they are still being listed.
    pub(super) families: Option<&'a crate::system_fonts::FontFamilies>,
}

/// Which display mode a font row sets.
#[derive(Clone, Copy, Eq, PartialEq)]
enum FontRow {
    Live,
    Source,
}

/// Lists the default font, a separator, and the installed families: every family for live
/// editing, the monospace ones for source editing.
fn sheet_font_selector(
    ui: &mut egui::Ui,
    row: FontRow,
    selected: &mut SheetFont,
    families: Option<&crate::system_fonts::FontFamilies>,
    (width, language): (f32, Language),
) {
    let default_label = text(
        language,
        match row {
            FontRow::Live => "settings-font-default",
            FontRow::Source => "settings-source-font-default",
        },
    );
    let selected_text = match &*selected {
        SheetFont::Default => default_label.clone(),
        SheetFont::Family(name) => name.clone(),
    };
    egui::ComboBox::from_id_salt(match row {
        FontRow::Live => "texcel_live_font",
        FontRow::Source => "texcel_source_font",
    })
    .selected_text(selected_text)
    .width(width)
    .height(360.0)
    .show_ui(ui, |ui| {
        visual::prepare_context_menu(ui);
        ui.selectable_value(selected, SheetFont::Default, default_label);
        ui.separator();
        let Some(families) = families else {
            ui.add_enabled(
                false,
                egui::Label::new(text(language, "settings-font-loading")),
            );
            return;
        };
        let names = match row {
            FontRow::Live => &families.all,
            FontRow::Source => &families.monospace,
        };
        for family in names {
            let choice = SheetFont::Family(family.clone());
            ui.selectable_value(selected, choice, family.as_str());
        }
    });
}

/// Draws one font row: the font, and its text size right of it as in a word processor.
fn sheet_font_row(
    ui: &mut egui::Ui,
    row: FontRow,
    choice: &mut crate::settings::SheetFontChoice,
    families: Option<&crate::system_fonts::FontFamilies>,
    language: Language,
) {
    let width = control_width(ui);
    ui.horizontal(|ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        ui.spacing_mut().item_spacing.x = visual::SPACE_8;
        let size_width = 84.0_f32.min(width / 3.0);
        let font_width = (width - size_width - visual::SPACE_8).max(60.0);
        sheet_font_selector(ui, row, &mut choice.font, families, (font_width, language));
        sheet_font_points_selector(ui, row, &mut choice.points, size_width, language);
    });
}

/// Draws app-wide appearance controls in their own sections.
pub(super) fn draw_appearance_page(
    ui: &mut egui::Ui,
    language_controls: LanguageControls<'_>,
    sheet_font: SheetFontControls<'_>,
    theme: &mut ThemeChoice,
    display: DisplayControls<'_>,
) {
    let LanguageControls {
        current: language,
        selected: language_choice,
    } = language_controls;
    let DisplayControls {
        show_invisibles,
        minimap_width,
    } = display;
    settings_page_header(
        ui,
        &text(language, "settings-page-appearance"),
        &text(language, "settings-page-appearance-help"),
    );
    settings_section(ui, &text(language, "settings-theme-section"));
    settings_row(ui, &text(language, "settings-theme"), |ui| {
        theme_selector(ui, theme, language)
    });

    ui.add_space(visual::SPACE_4);
    settings_section(ui, &text(language, "settings-language-section"));
    settings_row(ui, &text(language, "settings-language"), |ui| {
        language_selector(ui, language_choice, language);
    });

    ui.add_space(visual::SPACE_4);
    settings_section(ui, &text(language, "settings-font-section"));
    let SheetFontControls {
        live,
        source,
        families,
    } = sheet_font;
    settings_row(ui, &text(language, "settings-live-font"), |ui| {
        sheet_font_row(ui, FontRow::Live, live, families, language);
    });
    settings_row(ui, &text(language, "settings-source-font"), |ui| {
        ui.vertical(|ui| {
            sheet_font_row(ui, FontRow::Source, source, families, language);
            font_preview(ui, language);
        });
    });

    ui.add_space(visual::SPACE_4);
    settings_section(ui, &text(language, "settings-edit-display-section"));
    settings_row(
        ui,
        &text(language, "settings-show-invisibles-label"),
        |ui| {
            ui.checkbox(show_invisibles, text(language, "settings-show-invisibles"));
        },
    );
    settings_row(ui, &text(language, "settings-minimap-width"), |ui| {
        use crate::settings::MinimapWidth;
        ui.horizontal(|ui| {
            for (width, key) in [
                (MinimapWidth::Wide, "settings-minimap-wide"),
                (MinimapWidth::Medium, "settings-minimap-medium"),
                (MinimapWidth::Narrow, "settings-minimap-narrow"),
            ] {
                ui.selectable_value(minimap_width, width, text(language, key));
            }
        });
    });
}

/// Picks one display mode's text size in points from the offered list.
fn sheet_font_points_selector(
    ui: &mut egui::Ui,
    row: FontRow,
    sheet_font_points: &mut f32,
    width: f32,
    language: Language,
) {
    let label = text(
        language,
        match row {
            FontRow::Live => "settings-live-font-size",
            FontRow::Source => "settings-source-font-size",
        },
    );
    let points_text = |points: f32| {
        Message::new("settings-sheet-font-points")
            .with_text("points", points_label(points))
            .resolve(language)
    };
    let response = egui::ComboBox::from_id_salt(match row {
        FontRow::Live => "texcel_live_font_points",
        FontRow::Source => "texcel_source_font_points",
    })
    .selected_text(points_text(*sheet_font_points))
    .width(width)
    .show_ui(ui, |ui| {
        visual::prepare_context_menu(ui);
        for points in crate::settings::sheet_font_point_choices() {
            ui.selectable_value(sheet_font_points, points, points_text(points));
        }
    })
    .response;
    response.on_hover_text(label);
}

/// Writes a size without a trailing ".0", keeping half points such as 10.5.
pub(super) fn points_label(points: f32) -> String {
    if points.fract() == 0.0 {
        format!("{points:.0}")
    } else {
        format!("{points:.1}")
    }
}
