//! Installs two sets of fonts into egui: the UI's, fixed to the OS standard fonts, and the
//! sheet's, chosen in Settings: the bundled Noto default or an installed family. Bundled Noto
//! fonts fill any glyph the first choices lack.

use super::*;
use crate::system_fonts::{SheetFontFaces, SystemFonts, egui_font_data};

#[cfg(test)]
#[path = "font_setup_test.rs"]
mod tests;

const NOTO_REGULAR: &str = "texcel-noto-sans-cjk-regular";
const NOTO_BOLD: &str = "texcel-noto-sans-cjk-bold";
const NOTO_MONO_REGULAR: &str = "texcel-noto-sans-mono-cjk-regular";
const NOTO_MONO_BOLD: &str = "texcel-noto-sans-mono-cjk-bold";

/// Whose fonts a piece of text uses: the app's own chrome, or the user's content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FontRole {
    Ui,
    Sheet,
}

impl FontRole {
    /// The proportional family for this role.
    pub(crate) fn text(self, bold: bool) -> FontFamily {
        match self {
            Self::Ui => ui_font_family(bold),
            Self::Sheet => grid_font_family(bold),
        }
    }

    /// The monospace family for this role.
    pub(crate) fn mono(self, bold: bool) -> FontFamily {
        match self {
            Self::Ui => ui_mono_font_family(bold),
            Self::Sheet => grid_mono_font_family(bold),
        }
    }
}

/// Returns the UI's proportional family; regular is egui's default family.
pub(crate) fn ui_font_family(bold: bool) -> FontFamily {
    if bold {
        FontFamily::Name("texcel-ui-bold".into())
    } else {
        FontFamily::Proportional
    }
}

/// Returns the UI's monospace family; regular is egui's default family.
pub(crate) fn ui_mono_font_family(bold: bool) -> FontFamily {
    if bold {
        FontFamily::Name("texcel-ui-mono-bold".into())
    } else {
        FontFamily::Monospace
    }
}

/// One sheet face egui holds, to tell whether the fonts must be installed again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum InstalledFace {
    Noto,
    NotoMono,
    Family(String),
}

/// The sheet faces egui holds for live editing and for source editing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InstalledSheetFonts {
    pub(crate) live: InstalledFace,
    pub(crate) source: InstalledFace,
}

/// The sheet's monospace faces for source editing, inline code, and the column width unit.
#[derive(Clone, Copy)]
pub(crate) enum MonoFaces<'a> {
    /// Noto Sans Mono CJK JP, the default: a full-width character is two half-widths.
    Noto,
    /// An installed monospace family chosen in Settings, with Noto for the glyphs it lacks.
    Os(&'a SheetFontFaces),
}

/// The sheet's regular text faces as installed: the bundled default or an installed family.
#[derive(Clone, Copy)]
pub(crate) enum SheetFaces<'a> {
    /// Noto Sans CJK JP, the default in every display language.
    Noto,
    /// An installed family chosen in Settings, with Noto for the glyphs it lacks.
    Os(&'a SheetFontFaces),
}

const SHEET_OS_REGULAR: &str = "texcel-sheet-os-regular";
const SHEET_OS_BOLD: &str = "texcel-sheet-os-bold";
const SHEET_OS_MONO_REGULAR: &str = "texcel-sheet-os-mono-regular";
const SHEET_OS_MONO_BOLD: &str = "texcel-sheet-os-mono-bold";
/// Noto entries that follow another face, for the glyphs that face lacks.
const NOTO_AFTER_SHEET_REGULAR: &str = "texcel-noto-after-sheet-regular";
const NOTO_AFTER_SHEET_BOLD: &str = "texcel-noto-after-sheet-bold";
const NOTO_MONO_AFTER_SHEET_REGULAR: &str = "texcel-noto-mono-after-sheet-regular";
const NOTO_MONO_AFTER_SHEET_BOLD: &str = "texcel-noto-mono-after-sheet-bold";

/// Installs the UI fonts and the sheet fonts. egui's own fonts are not installed: they are
/// only for the startup message, shown before these fonts are ready.
pub(super) fn install_texcel_fonts(
    ctx: &egui::Context,
    sheet: SheetFaces<'_>,
    mono: MonoFaces<'_>,
    system: &SystemFonts,
) {
    let mut definitions = egui::FontDefinitions::empty();
    let noto_regular = include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").as_slice();
    let noto_bold = include_bytes!("../../assets/fonts/NotoSansCJKjp-Bold.otf").as_slice();
    for (name, bytes) in [
        (NOTO_REGULAR, noto_regular),
        (NOTO_BOLD, noto_bold),
        (
            NOTO_MONO_REGULAR,
            include_bytes!("../../assets/fonts/NotoSansMonoCJKjp-Regular.otf").as_slice(),
        ),
        (
            NOTO_MONO_BOLD,
            include_bytes!("../../assets/fonts/NotoSansMonoCJKjp-Bold.otf").as_slice(),
        ),
    ] {
        definitions.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    }

    // OS fonts found at startup, Latin before Japanese as the OS itself orders them. egui
    // puts a fallback face's glyphs on the first face's baseline, so no face is moved.
    let mut system_regular = Vec::new();
    let mut system_bold = Vec::new();
    let slots = [
        ("texcel-system-latin", &system.latin, false),
        ("texcel-system-latin-bold", &system.latin_bold, true),
        ("texcel-system-japanese", &system.japanese, false),
        ("texcel-system-japanese-bold", &system.japanese_bold, true),
    ];
    for (name, font, bold) in slots {
        let Some(font) = font else { continue };
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(egui_font_data(font)));
        if bold {
            system_bold.push(name.to_owned());
        } else {
            system_regular.push(name.to_owned());
        }
    }

    let (sheet_regular, sheet_bold) = install_sheet_faces(&mut definitions, sheet);
    let (mono_regular, mono_bold) = install_mono_faces(&mut definitions, mono);
    let families = [
        // The UI always uses the OS fonts; it has no setting of its own.
        (
            ui_font_family(false),
            ui_font_order(&system_regular, NOTO_REGULAR),
        ),
        (ui_font_family(true), ui_font_order(&system_bold, NOTO_BOLD)),
        (
            ui_mono_font_family(false),
            vec![NOTO_MONO_REGULAR.to_owned()],
        ),
        (ui_mono_font_family(true), vec![NOTO_MONO_BOLD.to_owned()]),
        (grid_font_family(false), sheet_regular),
        (grid_font_family(true), sheet_bold),
        // Source editing's font, also used for inline code and the column width unit.
        (grid_mono_font_family(false), mono_regular),
        (grid_mono_font_family(true), mono_bold),
    ];
    for (family, order) in families {
        definitions.families.insert(family, order);
    }
    ctx.set_fonts(definitions);
}

/// Adds the sheet's text faces and returns its regular and bold font orders. Noto follows a
/// face that is not Noto for the glyphs the face lacks.
fn install_sheet_faces(
    definitions: &mut egui::FontDefinitions,
    sheet: SheetFaces<'_>,
) -> (Vec<String>, Vec<String>) {
    let noto_regular = include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").as_slice();
    let noto_bold = include_bytes!("../../assets/fonts/NotoSansCJKjp-Bold.otf").as_slice();
    let SheetFaces::Os(faces) = sheet else {
        return (vec![NOTO_REGULAR.to_owned()], vec![NOTO_BOLD.to_owned()]);
    };
    (
        add_with_noto(
            definitions,
            (SHEET_OS_REGULAR, egui_font_data(&faces.regular)),
            (NOTO_AFTER_SHEET_REGULAR, noto_regular),
        ),
        add_with_noto(
            definitions,
            (SHEET_OS_BOLD, bold_font_data(faces)),
            (NOTO_AFTER_SHEET_BOLD, noto_bold),
        ),
    )
}

/// Adds the sheet's monospace faces and returns their regular and bold font orders. Noto
/// Sans Mono follows an installed family for the glyphs it lacks.
fn install_mono_faces(
    definitions: &mut egui::FontDefinitions,
    mono: MonoFaces<'_>,
) -> (Vec<String>, Vec<String>) {
    let MonoFaces::Os(faces) = mono else {
        return (
            vec![NOTO_MONO_REGULAR.to_owned()],
            vec![NOTO_MONO_BOLD.to_owned()],
        );
    };
    let noto_regular =
        include_bytes!("../../assets/fonts/NotoSansMonoCJKjp-Regular.otf").as_slice();
    let noto_bold = include_bytes!("../../assets/fonts/NotoSansMonoCJKjp-Bold.otf").as_slice();
    (
        add_with_noto(
            definitions,
            (SHEET_OS_MONO_REGULAR, egui_font_data(&faces.regular)),
            (NOTO_MONO_AFTER_SHEET_REGULAR, noto_regular),
        ),
        add_with_noto(
            definitions,
            (SHEET_OS_MONO_BOLD, bold_font_data(faces)),
            (NOTO_MONO_AFTER_SHEET_BOLD, noto_bold),
        ),
    )
}

/// How much a synthetic bold thickens the strokes, as a fraction of the font size. This is
/// the strength FreeType uses for its synthetic bold.
pub(super) const SYNTHETIC_BOLD: f32 = 1.0 / 24.0;

/// The bold face of an installed family. A family without a bold face draws bold text with
/// its regular face, thickened, as the OS does for such fonts.
fn bold_font_data(faces: &SheetFontFaces) -> egui::FontData {
    match &faces.bold {
        Some(bold) => egui_font_data(bold),
        None => egui_font_data(&faces.regular).embolden(SYNTHETIC_BOLD),
    }
}

/// Adds a primary face and a Noto entry behind it; returns their order.
fn add_with_noto(
    definitions: &mut egui::FontDefinitions,
    (name, data): (&str, egui::FontData),
    (noto_name, noto_bytes): (&str, &'static [u8]),
) -> Vec<String> {
    let noto = egui::FontData::from_static(noto_bytes);
    definitions
        .font_data
        .insert(name.to_owned(), Arc::new(data));
    definitions
        .font_data
        .insert(noto_name.to_owned(), Arc::new(noto));
    vec![name.to_owned(), noto_name.to_owned()]
}

/// The UI's order: the OS fonts, then the bundled Noto for any glyph they lack.
pub(super) fn ui_font_order(system: &[String], noto: &str) -> Vec<String> {
    system
        .iter()
        .cloned()
        .chain(std::iter::once(noto.to_owned()))
        .collect()
}

/// The formula bar's text: the sheet's font and text size from Settings, the font the cells
/// use in this display mode (monospace in source editing). The sheet zoom never changes it.
pub(crate) fn formula_bar_font(sheet_font_points: f32, source: bool) -> FontId {
    let size = grid_font_size(sheet_scale(sheet_font_points, 1.0) / ui_zoom());
    FontId::new(
        size,
        if source {
            grid_mono_font_family(false)
        } else {
            grid_font_family(false)
        },
    )
}

/// The formula bar's height for its font: the standard control height, or taller when a
/// large sheet text size needs it.
pub(crate) fn formula_bar_height(ui: &egui::Ui, font: &FontId) -> f32 {
    let line = ui.fonts_mut(|fonts| fonts.row_height(font));
    (line + FORMULA_BAR_VERTICAL_PADDING * 2.0)
        .ceil()
        .max(CHROME_CONTROL_HEIGHT)
}

/// Space above and below the formula bar's text line, small enough that the default size
/// fits the standard height on Windows, where the sheet text is largest beside the UI.
const FORMULA_BAR_VERTICAL_PADDING: f32 = 4.0;
