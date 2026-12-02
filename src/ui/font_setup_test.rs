use super::*;
use crate::system_fonts::SystemFont;

/// Installs fonts and returns egui's fonts once they take effect on the next frame.
fn installed_definitions(sheet: SheetFaces<'_>, system: &SystemFonts) -> egui::FontDefinitions {
    let ctx = egui::Context::default();
    install_texcel_fonts(&ctx, sheet, MonoFaces::Noto, system);
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    ctx.fonts(|fonts| fonts.definitions().clone())
}

/// A bundled font standing in for an OS font face.
fn stand_in_face() -> SystemFont {
    SystemFont {
        bytes: std::sync::Arc::new(
            include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").to_vec(),
        ),
        index: 0,
        variation_weight: None,
    }
}

#[test]
// The UI keeps the OS fonts whatever the sheet uses, and the sheet uses only its own faces,
// with Noto behind them; monospace stays Noto for the column width unit.
fn ui_and_sheet_fonts_are_set_apart() {
    let system = SystemFonts {
        latin: Some(stand_in_face()),
        ..SystemFonts::default()
    };
    let families = installed_definitions(SheetFaces::Inter, &system).families;
    assert_eq!(families[&ui_font_family(false)][0], "texcel-system-latin");
    assert_eq!(
        families[&grid_font_family(false)],
        [INTER_REGULAR, NOTO_AFTER_SHEET_REGULAR]
    );
    assert_eq!(
        families[&grid_font_family(true)],
        [INTER_BOLD, NOTO_AFTER_SHEET_BOLD]
    );
    assert_eq!(families[&grid_mono_font_family(false)], [NOTO_MONO_REGULAR]);
    // The missing OS bold leaves Noto bold first in the UI.
    assert_eq!(families[&ui_font_family(true)][0], NOTO_BOLD);

    let families = installed_definitions(SheetFaces::Noto, &SystemFonts::default()).families;
    assert_eq!(families[&ui_font_family(false)], [NOTO_REGULAR]);
    assert_eq!(families[&grid_font_family(false)], [NOTO_REGULAR]);
    assert_eq!(families[&grid_font_family(true)], [NOTO_BOLD]);

    // An installed family without a bold face draws bold text with its regular face.
    let chosen = crate::system_fonts::SheetFontFaces {
        regular: stand_in_face(),
        bold: None,
    };
    let definitions = installed_definitions(SheetFaces::Os(&chosen), &system);
    assert_eq!(
        definitions.families[&grid_font_family(false)],
        [SHEET_OS_REGULAR, NOTO_AFTER_SHEET_REGULAR]
    );
    assert_eq!(
        definitions.families[&grid_font_family(true)],
        [SHEET_OS_BOLD, NOTO_AFTER_SHEET_BOLD]
    );
    assert!(definitions.font_data.contains_key(SHEET_OS_BOLD));
}

#[test]
// egui's own fonts are only for the startup message; once Texcel's fonts are installed every
// family is built from the bundled and OS fonts alone.
fn egui_default_fonts_are_not_installed() {
    let definitions = installed_definitions(SheetFaces::Inter, &SystemFonts::default());
    let egui_fonts = egui::FontDefinitions::default()
        .font_data
        .into_keys()
        .collect::<Vec<_>>();
    assert!(!egui_fonts.is_empty());
    for name in &egui_fonts {
        assert!(
            !definitions.font_data.contains_key(name),
            "{name} is installed"
        );
    }
    for order in definitions.families.values() {
        assert!(
            order.iter().all(|name| !egui_fonts.contains(name)),
            "{order:?}"
        );
    }
}

#[test]
// Inter is one variable file read at two weights, and Noto behind it sits on Inter's baseline.
fn inter_is_read_at_two_weights_with_noto_on_its_baseline() {
    let definitions = installed_definitions(SheetFaces::Inter, &SystemFonts::default());
    let weight = |name: &str| definitions.font_data[name].tweak.coords.clone();
    assert_eq!(
        weight(INTER_REGULAR),
        egui::epaint::text::VariationCoords::new([(b"wght", 400.0)])
    );
    assert_eq!(
        weight(INTER_BOLD),
        egui::epaint::text::VariationCoords::new([(b"wght", 700.0)])
    );
    let noto = include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").as_slice();
    let expected = baseline_shift_between((INTER_BYTES, 0), (noto, 0)).expect("metrics");
    assert_ne!(expected, 0.0);
    assert_eq!(
        definitions.font_data[NOTO_AFTER_SHEET_REGULAR]
            .tweak
            .y_offset_factor,
        expected
    );
}

#[test]
// The formula bar uses the sheet's font and its text size from Settings, as the cells do at
// 100%: proportional in live editing and monospace in source editing.
fn formula_bar_uses_the_sheet_font_and_size() {
    for points in [crate::settings::default_sheet_font_points(), 20.0] {
        let live = formula_bar_font(points, false);
        assert_eq!(live.family, grid_font_family(false));
        // egui scales the UI by `ui_zoom`, so this is the sheet's size on screen.
        let on_screen = live.size * ui_zoom();
        let expected = crate::settings::font_points_to_logical(points);
        assert!(
            (on_screen - expected).abs() < 0.01,
            "{on_screen} vs {expected}"
        );
        let source = formula_bar_font(points, true);
        assert_eq!(source.family, grid_mono_font_family(false));
        assert_eq!(source.size, live.size);
    }
}

#[test]
// Verify that the OS Japanese face is moved onto the Latin face's baseline, and left alone when
// no Latin face comes before it.
fn os_japanese_face_shares_the_latin_baseline() {
    let face = |bytes: &'static [u8]| SystemFont {
        bytes: std::sync::Arc::new(bytes.to_vec()),
        index: 0,
        variation_weight: None,
    };
    let latin = face(include_bytes!(
        "../../assets/fonts/NotoSansCJKjp-Regular.otf"
    ));
    let japanese = face(include_bytes!(
        "../../assets/fonts/NotoSansMonoCJKjp-Regular.otf"
    ));
    let expected = crate::system_fonts::baseline_shift(&latin, &japanese).expect("metrics");
    let offset = |system: &SystemFonts| {
        let ctx = egui::Context::default();
        install_texcel_fonts(&ctx, SheetFaces::Noto, MonoFaces::Noto, system);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts(|fonts| {
            fonts.definitions().font_data["texcel-system-japanese"]
                .tweak
                .y_offset_factor
        })
    };
    let with_latin = SystemFonts {
        latin: Some(latin),
        japanese: Some(japanese.clone()),
        ..SystemFonts::default()
    };
    assert_eq!(offset(&with_latin), expected);
    let alone = SystemFonts {
        japanese: Some(japanese),
        ..SystemFonts::default()
    };
    assert_eq!(offset(&alone), 0.0);
}

#[test]
// A monospace family chosen for source editing becomes the sheet's monospace font, with Noto
// Sans Mono behind it for the glyphs it lacks; the live editing font is left alone.
fn a_chosen_source_font_becomes_the_sheet_monospace_font() {
    let chosen = crate::system_fonts::SheetFontFaces {
        regular: stand_in_face(),
        bold: None,
    };
    let ctx = egui::Context::default();
    install_texcel_fonts(
        &ctx,
        SheetFaces::Inter,
        MonoFaces::Os(&chosen),
        &SystemFonts::default(),
    );
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let families = ctx.fonts(|fonts| fonts.definitions().families.clone());
    assert_eq!(
        families[&grid_mono_font_family(false)],
        [SHEET_OS_MONO_REGULAR, NOTO_MONO_AFTER_SHEET_REGULAR]
    );
    assert_eq!(
        families[&grid_mono_font_family(true)],
        [SHEET_OS_MONO_BOLD, NOTO_MONO_AFTER_SHEET_BOLD]
    );
    assert_eq!(families[&grid_font_family(false)][0], INTER_REGULAR);
}
