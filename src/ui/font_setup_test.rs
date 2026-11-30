use super::*;
use crate::system_fonts::SystemFont;

/// Font names as egui's fallback list would give them.
fn fallback() -> Vec<String> {
    vec!["egui-latin".to_owned(), "egui-emoji".to_owned()]
}

#[test]
// Verify each sheet preset's order, and that a missing OS font leaves the Noto order.
fn sheet_font_order_follows_the_preset() {
    let system = vec!["os-latin".to_owned(), "os-japanese".to_owned()];
    assert_eq!(
        font_fallback_order(FontPreset::System, &fallback(), "noto", &system, false),
        [
            "os-latin",
            "os-japanese",
            "noto",
            "egui-latin",
            "egui-emoji"
        ]
    );
    assert_eq!(
        font_fallback_order(FontPreset::System, &fallback(), "noto", &[], false),
        font_fallback_order(FontPreset::NotoSansJp, &fallback(), "noto", &system, false)
    );
    assert_eq!(
        font_fallback_order(FontPreset::Default, &fallback(), "noto", &system, false),
        ["egui-latin", "egui-emoji", "noto"]
    );
    assert_eq!(
        font_fallback_order(FontPreset::Default, &fallback(), "noto-bold", &system, true),
        ["noto-bold", "egui-latin", "egui-emoji"]
    );
}

/// Installs fonts and returns egui's families once they take effect on the next frame.
fn installed_families(
    preset: FontPreset,
    system: &SystemFonts,
) -> std::collections::BTreeMap<FontFamily, Vec<String>> {
    let ctx = egui::Context::default();
    install_texcel_fonts(&ctx, preset, system);
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    ctx.fonts(|fonts| fonts.definitions().families.clone())
}

#[test]
// Verify that the UI uses the OS fonts whatever the sheet preset, and the sheet only its own.
fn ui_and_sheet_fonts_are_set_apart() {
    let os_font = SystemFont {
        bytes: std::sync::Arc::new(
            include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").to_vec(),
        ),
        index: 0,
        variation_weight: None,
    };
    let system = SystemFonts {
        latin: Some(os_font),
        ..SystemFonts::default()
    };

    let families = installed_families(FontPreset::Default, &system);
    assert_eq!(families[&ui_font_family(false)][0], "texcel-system-latin");
    assert!(
        !families[&grid_font_family(false)].contains(&"texcel-system-latin".to_owned()),
        "the Default sheet preset does not use the OS font"
    );

    let families = installed_families(FontPreset::System, &system);
    assert_eq!(families[&grid_font_family(false)][0], "texcel-system-latin");
    // The missing OS bold leaves Noto bold first, and monospace stays Noto for column widths.
    assert_eq!(families[&grid_font_family(true)][0], NOTO_BOLD);
    assert_eq!(
        families[&grid_mono_font_family(false)][0],
        NOTO_MONO_REGULAR
    );
    assert_eq!(families[&ui_font_family(true)][0], NOTO_BOLD);

    let families = installed_families(FontPreset::System, &SystemFonts::default());
    assert_eq!(families[&ui_font_family(false)][0], NOTO_REGULAR);
    assert_eq!(families[&grid_font_family(false)][0], NOTO_REGULAR);
    assert!(
        families
            .values()
            .all(|order| order.contains(&"Hack".to_owned()))
    );
}

#[test]
// Verify that the formula bar uses the sheet's monospace family at the UI text size.
fn formula_bar_uses_the_sheet_monospace_font() {
    let font = formula_bar_font();
    assert_eq!(font.family, grid_mono_font_family(false));
    assert_eq!(font.size, visual::BODY_SIZE);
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
        install_texcel_fonts(&ctx, FontPreset::System, system);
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
