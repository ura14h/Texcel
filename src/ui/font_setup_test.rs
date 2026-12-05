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
    let families = installed_definitions(SheetFaces::Noto, &system).families;
    assert_eq!(families[&ui_font_family(false)][0], "texcel-system-latin");
    assert_eq!(families[&grid_font_family(false)], [NOTO_REGULAR]);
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
    let definitions = installed_definitions(SheetFaces::Noto, &SystemFonts::default());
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

/// Inter, a Latin face without Japanese glyphs whose metrics differ from Noto's.
fn inter_face() -> SystemFont {
    SystemFont {
        bytes: std::sync::Arc::new(include_bytes!("../../tests/fonts/Inter-Variable.ttf").to_vec()),
        index: 0,
        variation_weight: None,
    }
}

/// Lays out each text in its family and returns, for the last glyph of each, how far the top
/// of its drawn image lies below the first glyph's baseline.
fn last_glyph_tops(
    sheet: SheetFaces<'_>,
    system: &SystemFonts,
    texts: &[(&str, FontFamily)],
) -> Vec<f32> {
    let ctx = egui::Context::default();
    install_texcel_fonts(&ctx, sheet, MonoFaces::Noto, system);
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let mut tops = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for (text, family) in texts {
            let galley = ui.painter().layout_no_wrap(
                (*text).to_owned(),
                egui::FontId::new(48.0, family.clone()),
                egui::Color32::BLACK,
            );
            let glyphs = &galley.rows[0].row.glyphs;
            let last = glyphs.last().expect("a glyph");
            tops.push(last.pos.y + last.uv_rect.offset.y - glyphs[0].pos.y);
        }
    });
    output.textures_delta.clear();
    tops
}

#[test]
// Japanese drawn by the Noto fallback behind a Latin face sits on that face's baseline exactly
// as Noto alone draws it, in the UI and in a sheet font chosen in Settings. egui already
// shares one baseline across faces, so a further shift put the kanji below the Latin text.
fn japanese_after_a_latin_face_sits_on_its_baseline() {
    let alone = last_glyph_tops(
        SheetFaces::Noto,
        &SystemFonts::default(),
        &[("日", grid_font_family(false))],
    )[0];
    let chosen = crate::system_fonts::SheetFontFaces {
        regular: inter_face(),
        bold: None,
    };
    let system = SystemFonts {
        latin: Some(inter_face()),
        japanese: Some(stand_in_face()),
        ..SystemFonts::default()
    };
    let mixed = last_glyph_tops(
        SheetFaces::Os(&chosen),
        &system,
        &[
            ("H日", ui_font_family(false)),
            ("H日", grid_font_family(false)),
        ],
    );
    for top in mixed {
        assert!((top - alone).abs() < 0.5, "{top} vs {alone}");
    }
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
        SheetFaces::Noto,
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
    assert_eq!(families[&grid_font_family(false)][0], NOTO_REGULAR);
}

#[test]
// A sheet font with one-bit embedded bitmaps, as MS Gothic and MS Mincho have, is drawn from
// its outlines in the text color. epaint took such glyphs for color emoji and drew them white.
fn monochrome_bitmap_glyphs_take_the_text_color() {
    use skrifa::MetadataProvider as _;
    let bytes = inter_with_monochrome_bitmap();
    let font = skrifa::FontRef::new(&bytes).expect("the font parses");
    let glyph_id = font.charmap().map('H').expect("H is mapped");
    let bitmap = font
        .bitmap_strikes()
        .glyph_for_size(skrifa::instance::Size::new(16.0), glyph_id)
        .expect("H has an embedded bitmap");
    assert!(matches!(bitmap.data, skrifa::bitmap::BitmapData::Mask(_)));

    let faces = crate::system_fonts::SheetFontFaces {
        regular: SystemFont {
            bytes: std::sync::Arc::new(bytes),
            index: 0,
            variation_weight: None,
        },
        bold: None,
    };
    let ctx = egui::Context::default();
    install_texcel_fonts(
        &ctx,
        SheetFaces::Os(&faces),
        MonoFaces::Noto,
        &SystemFonts::default(),
    );
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let mut galley = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        galley = Some(ui.painter().layout_no_wrap(
            "H".to_owned(),
            egui::FontId::new(16.0, grid_font_family(false)),
            egui::Color32::RED,
        ));
    });
    output.textures_delta.clear();
    let galley = galley.expect("the text was laid out");
    let glyph = &galley.rows[0].row.glyphs[0];
    assert!(!glyph.uv_rect.is_nothing(), "the glyph is drawn");
    assert!(!glyph.is_color, "the glyph takes the text color");
}

#[test]
// A chosen family without a bold face draws bold text with its regular face thickened, as the
// OS does for MS Gothic and the like: the strokes get wider and the advance stays the same. A
// family with a bold face uses that face as it is.
fn a_family_without_bold_gets_a_synthetic_bold() {
    let without_bold = crate::system_fonts::SheetFontFaces {
        regular: stand_in_face(),
        bold: None,
    };
    let ctx = egui::Context::default();
    install_texcel_fonts(
        &ctx,
        SheetFaces::Os(&without_bold),
        MonoFaces::Os(&without_bold),
        &SystemFonts::default(),
    );
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    let mut galleys = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for bold in [false, true] {
            galleys.push(ui.painter().layout_no_wrap(
                "H".to_owned(),
                egui::FontId::new(48.0, grid_font_family(bold)),
                egui::Color32::BLACK,
            ));
        }
    });
    output.textures_delta.clear();
    let [regular, bold] = [&galleys[0], &galleys[1]].map(|galley| galley.rows[0].row.glyphs[0]);
    assert_eq!(bold.advance_width, regular.advance_width);
    // The ink is the glyph's total coverage in the font atlas, not its box, which only
    // makes room for the thickening.
    let atlas = ctx.fonts(|fonts| fonts.image());
    let ink = |glyph: egui::epaint::text::Glyph| {
        let [min_x, min_y] = glyph.uv_rect.min.map(usize::from);
        let [max_x, max_y] = glyph.uv_rect.max.map(usize::from);
        (min_y..max_y)
            .flat_map(|y| (min_x..max_x).map(move |x| (x, y)))
            .map(|(x, y)| u32::from(atlas[(x, y)].a()))
            .sum::<u32>()
    };
    // 48 points thickened by a 24th of the size is 2 pixels wider in every stem.
    assert!(ink(bold) > ink(regular) * 11 / 10, "bold strokes are wider");
    let definitions = ctx.fonts(|fonts| fonts.definitions().clone());
    assert_eq!(definitions.font_data[SHEET_OS_REGULAR].embolden, 0.0);
    assert_eq!(
        definitions.font_data[SHEET_OS_BOLD].embolden,
        SYNTHETIC_BOLD
    );
    assert_eq!(
        definitions.font_data[SHEET_OS_MONO_BOLD].embolden,
        SYNTHETIC_BOLD
    );

    let with_bold = crate::system_fonts::SheetFontFaces {
        regular: stand_in_face(),
        bold: Some(stand_in_face()),
    };
    let definitions = installed_definitions(SheetFaces::Os(&with_bold), &SystemFonts::default());
    assert_eq!(definitions.font_data[SHEET_OS_BOLD].embolden, 0.0);
}

/// Inter with a one-bit `EBLC`/`EBDT` strike for `H`, like the embedded bitmaps of MS Gothic.
fn inter_with_monochrome_bitmap() -> Vec<u8> {
    use skrifa::MetadataProvider as _;
    let inter = include_bytes!("../../tests/fonts/Inter-Variable.ttf");
    let glyph = skrifa::FontRef::new(inter)
        .expect("Inter parses")
        .charmap()
        .map('H')
        .expect("H is mapped")
        .to_u32();
    let glyph = u16::try_from(glyph).expect("a 16-bit glyph id");

    // EBDT: the header, then one format 1 glyph: small metrics and an 8x8 byte-aligned bitmap.
    let mut ebdt = vec![0, 2, 0, 0];
    ebdt.extend([8, 8, 0, 8, 8]);
    ebdt.extend([0xFF; 8]);
    let image_length = u32::try_from(ebdt.len() - 4).expect("small");

    // EBLC: the header, one 16 ppem strike, its subtable record, and a format 1 subtable whose
    // two offsets bound the glyph's image after the EBDT header.
    let mut eblc = vec![0, 2, 0, 0];
    eblc.extend(1u32.to_be_bytes());
    eblc.extend(56u32.to_be_bytes()); // Subtable list offset: after the header and the strike.
    eblc.extend(24u32.to_be_bytes()); // Subtable list size.
    eblc.extend(1u32.to_be_bytes()); // Number of subtables.
    eblc.extend(0u32.to_be_bytes()); // Color reference.
    let line_metrics = [8, 0, 8, 1, 0, 0, 0, 0, 8, 0, 0, 0];
    eblc.extend(line_metrics);
    eblc.extend(line_metrics);
    eblc.extend(glyph.to_be_bytes());
    eblc.extend(glyph.to_be_bytes());
    eblc.extend([16, 16, 1, 1]); // ppem x and y, bit depth, horizontal metrics.
    eblc.extend(glyph.to_be_bytes());
    eblc.extend(glyph.to_be_bytes());
    eblc.extend(8u32.to_be_bytes()); // Subtable offset from the list.
    eblc.extend(1u16.to_be_bytes()); // Index format.
    eblc.extend(1u16.to_be_bytes()); // Image format.
    eblc.extend(4u32.to_be_bytes()); // Image data offset in EBDT.
    eblc.extend(0u32.to_be_bytes());
    eblc.extend(image_length.to_be_bytes());

    with_tables(inter, vec![(*b"EBDT", ebdt), (*b"EBLC", eblc)])
}

/// Rebuilds an sfnt file with extra tables, keeping the table records sorted by tag.
/// Checksums are left zero, since the font readers do not check them.
fn with_tables(font: &[u8], extra: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    let read = |at: usize, length: usize| -> usize {
        font[at..at + length]
            .iter()
            .fold(0, |value, byte| (value << 8) | usize::from(*byte))
    };
    let mut tables = (0..read(4, 2))
        .map(|index| {
            let record = 12 + 16 * index;
            let (offset, length) = (read(record + 8, 4), read(record + 12, 4));
            let tag: [u8; 4] = font[record..record + 4].try_into().expect("4 bytes");
            (tag, font[offset..offset + length].to_vec())
        })
        .collect::<Vec<_>>();
    tables.extend(extra);
    tables.sort_by_key(|(tag, _)| *tag);

    let count = u16::try_from(tables.len()).expect("few tables");
    let power = 1u16 << (15 - count.leading_zeros());
    let mut file = font[0..4].to_vec();
    for value in [
        count,
        power * 16,
        power.trailing_zeros() as u16,
        (count - power) * 16,
    ] {
        file.extend(value.to_be_bytes());
    }
    let header_length = 12 + 16 * tables.len();
    let mut data = Vec::new();
    for (tag, bytes) in &tables {
        let offset = u32::try_from(header_length + data.len()).expect("small font");
        let length = u32::try_from(bytes.len()).expect("small table");
        file.extend(tag);
        file.extend(0u32.to_be_bytes());
        file.extend(offset.to_be_bytes());
        file.extend(length.to_be_bytes());
        data.extend(bytes);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    file.extend(data);
    file
}
