//! Installs two sets of fonts into egui: the UI's, fixed to the OS standard fonts, and the
//! sheet's, chosen in Settings. Bundled Noto fonts fill any glyph the first choices lack.

use super::*;
use crate::system_fonts::{SystemFont, SystemFonts, baseline_shift, egui_font_data};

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

/// Installs the UI fonts and the sheet fonts for `preset`.
pub(super) fn install_texcel_fonts(ctx: &egui::Context, preset: FontPreset, system: &SystemFonts) {
    let mut definitions = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            NOTO_REGULAR,
            include_bytes!("../../assets/fonts/NotoSansCJKjp-Regular.otf").as_slice(),
        ),
        (
            NOTO_BOLD,
            include_bytes!("../../assets/fonts/NotoSansCJKjp-Bold.otf").as_slice(),
        ),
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

    // OS fonts found at startup, Latin before Japanese as the OS itself orders them.
    let mut system_regular = Vec::new();
    let mut system_bold = Vec::new();
    // Each Japanese face follows the Latin face of its weight, whose baseline it must share.
    let slots: [(&str, &Option<SystemFont>, Option<&SystemFont>, bool); 4] = [
        ("texcel-system-latin", &system.latin, None, false),
        ("texcel-system-latin-bold", &system.latin_bold, None, true),
        (
            "texcel-system-japanese",
            &system.japanese,
            system.latin.as_ref(),
            false,
        ),
        (
            "texcel-system-japanese-bold",
            &system.japanese_bold,
            system.latin_bold.as_ref(),
            true,
        ),
    ];
    for (name, font, primary, bold) in slots {
        let Some(font) = font else { continue };
        let mut data = egui_font_data(font);
        if let Some(shift) = primary.and_then(|primary| baseline_shift(primary, font)) {
            data.tweak.y_offset_factor = shift;
        }
        definitions
            .font_data
            .insert(name.to_owned(), Arc::new(data));
        if bold {
            system_bold.push(name.to_owned());
        } else {
            system_regular.push(name.to_owned());
        }
    }

    let proportional_fallback = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let monospace_fallback = definitions
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    // The UI always uses the OS fonts; it has no setting of its own.
    let ui = [
        (
            ui_font_family(false),
            ui_font_order(&system_regular, NOTO_REGULAR, &proportional_fallback),
        ),
        (
            ui_font_family(true),
            ui_font_order(&system_bold, NOTO_BOLD, &proportional_fallback),
        ),
        (
            ui_mono_font_family(false),
            ui_font_order(&[], NOTO_MONO_REGULAR, &monospace_fallback),
        ),
        (
            ui_mono_font_family(true),
            ui_font_order(&[], NOTO_MONO_BOLD, &monospace_fallback),
        ),
    ];
    // The sheet follows the preset. Its monospace font stays Noto under the OS preset, so the
    // column width unit and the double width of Japanese characters do not vary by OS.
    let sheet = [
        (
            grid_font_family(false),
            font_fallback_order(
                preset,
                &proportional_fallback,
                NOTO_REGULAR,
                &system_regular,
                false,
            ),
        ),
        (
            grid_font_family(true),
            font_fallback_order(
                preset,
                &proportional_fallback,
                NOTO_BOLD,
                &system_bold,
                true,
            ),
        ),
        (
            grid_mono_font_family(false),
            font_fallback_order(preset, &monospace_fallback, NOTO_MONO_REGULAR, &[], false),
        ),
        (
            grid_mono_font_family(true),
            font_fallback_order(preset, &monospace_fallback, NOTO_MONO_BOLD, &[], true),
        ),
    ];
    for (family, mut order) in ui.into_iter().chain(sheet) {
        // Hack, egui's own monospace font, is the last resort for marks such as ↲.
        if !order.iter().any(|name| name == "Hack") {
            order.push("Hack".to_owned());
        }
        definitions.families.insert(family, order);
    }
    ctx.set_fonts(definitions);
}

/// The UI's order: OS fonts, then Noto, then egui's own fonts for emoji and symbols.
pub(super) fn ui_font_order(system: &[String], noto: &str, fallback: &[String]) -> Vec<String> {
    system
        .iter()
        .cloned()
        .chain(std::iter::once(noto.to_owned()))
        .chain(fallback.iter().cloned())
        .collect()
}

/// Returns the sheet's font order for one preset and weight.
pub(super) fn font_fallback_order(
    preset: FontPreset,
    fallback: &[String],
    noto: &str,
    system: &[String],
    bold: bool,
) -> Vec<String> {
    match preset {
        // A missing OS font leaves Noto first, the same as the Noto preset.
        FontPreset::System => ui_font_order(system, noto, fallback),
        // egui's default fonts have no bold face, so bold starts with Noto.
        FontPreset::Default if !bold => fallback
            .iter()
            .cloned()
            .chain(std::iter::once(noto.to_owned()))
            .collect(),
        FontPreset::Default | FontPreset::NotoSansJp => std::iter::once(noto.to_owned())
            .chain(fallback.iter().cloned())
            .collect(),
    }
}

/// The formula bar's text: the sheet's monospace font, at the UI's size. The bar belongs to
/// the window chrome, so sheet zoom never changes it.
pub(crate) fn formula_bar_font() -> FontId {
    FontId::new(visual::BODY_SIZE, grid_mono_font_family(false))
}
