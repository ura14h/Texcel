//! Finds the operating system's standard UI fonts on a worker thread and remembers where they
//! were found, so the next launch can load them without scanning every installed font.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

#[path = "system_fonts/cache.rs"]
mod cache;
#[path = "system_fonts/sheet.rs"]
mod sheet;
pub use sheet::{FontFamilyListLoader, SheetFontFaces, SheetFontLoader, sheet_font_cache_path};

#[cfg(test)]
#[path = "system_fonts_test.rs"]
mod tests;

/// How long the search may run before startup gives up and uses the bundled fonts.
const RESOLUTION_LIMIT: Duration = Duration::from_secs(10);

/// One OS font face, read into memory and ready for egui.
#[derive(Clone)]
pub struct SystemFont {
    pub(crate) bytes: Arc<Vec<u8>>,
    /// The face inside a collection file (`.ttc`); 0 for a single-face file.
    pub(crate) index: u32,
    /// A `wght` value to apply when bold comes from a variable font's weight axis.
    pub(crate) variation_weight: Option<f32>,
}

/// The standard UI fonts of this OS: a Latin face and a Japanese face, each regular and bold.
/// A slot is empty when the font is missing; the bundled Noto fonts fill in for it.
#[derive(Clone, Default)]
pub struct SystemFonts {
    pub(crate) latin: Option<SystemFont>,
    pub(crate) latin_bold: Option<SystemFont>,
    pub(crate) japanese: Option<SystemFont>,
    pub(crate) japanese_bold: Option<SystemFont>,
}

/// The four slots, in the order they are resolved and cached, and the two faces of the
/// family chosen for the sheet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Slot {
    Latin,
    LatinBold,
    Japanese,
    JapaneseBold,
    SheetRegular,
    SheetBold,
}

const SLOTS: [Slot; 4] = [
    Slot::Latin,
    Slot::LatinBold,
    Slot::Japanese,
    Slot::JapaneseBold,
];

impl Slot {
    fn is_bold(self) -> bool {
        matches!(self, Self::LatinBold | Self::JapaneseBold | Self::SheetBold)
    }
}

impl SystemFonts {
    fn slot_mut(&mut self, slot: Slot) -> &mut Option<SystemFont> {
        match slot {
            Slot::Latin | Slot::SheetRegular => &mut self.latin,
            Slot::LatinBold | Slot::SheetBold => &mut self.latin_bold,
            Slot::Japanese => &mut self.japanese,
            Slot::JapaneseBold => &mut self.japanese_bold,
        }
    }
}

/// Fonts known when the app is created: found already, or still being searched for.
pub enum StartupFonts {
    Ready(SystemFonts),
    Pending(SystemFontLoader),
}

/// Receives the result of the background font search.
pub struct SystemFontLoader {
    receiver: Receiver<SystemFonts>,
    started: Instant,
}

impl SystemFontLoader {
    /// Starts the search on its own thread. `cache` is where found fonts are remembered.
    pub fn start(cache: Option<PathBuf>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        // If the thread cannot start, the dropped sender makes `poll` fall back at once.
        let _ = std::thread::Builder::new()
            .name("texcel-system-fonts".to_owned())
            .spawn(move || {
                let _ = sender.send(resolve_system_fonts(cache.as_deref()));
            });
        Self {
            receiver,
            started: Instant::now(),
        }
    }

    /// Wraps a channel that a test fills by hand.
    #[cfg(test)]
    pub(crate) fn from_receiver(receiver: Receiver<SystemFonts>) -> Self {
        Self {
            receiver,
            started: Instant::now(),
        }
    }

    /// Waits up to `timeout` for the fonts; `None` means the search is still running.
    pub fn wait(&self, timeout: Duration) -> Option<SystemFonts> {
        match self.receiver.recv_timeout(timeout) {
            Ok(fonts) => Some(fonts),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(SystemFonts::default()),
        }
    }

    /// Returns the fonts once known. A search that stopped or ran too long yields no OS fonts.
    pub(crate) fn poll(&self) -> Option<SystemFonts> {
        match self.receiver.try_recv() {
            Ok(fonts) => Some(fonts),
            Err(TryRecvError::Disconnected) => Some(SystemFonts::default()),
            Err(TryRecvError::Empty) if self.started.elapsed() >= RESOLUTION_LIMIT => {
                Some(SystemFonts::default())
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// The cache file beside the settings file.
pub fn system_font_cache_path() -> Option<PathBuf> {
    Some(
        crate::settings::app_settings_path()?
            .parent()?
            .join("system-fonts.json"),
    )
}

/// Loads the cached fonts when they are still valid; otherwise scans and rewrites the cache.
fn resolve_system_fonts(cache_path: Option<&Path>) -> SystemFonts {
    if let Some(fonts) = cache_path.and_then(cache::load) {
        return fonts;
    }
    let (fonts, entries) = scan_system_fonts();
    // Only a complete result is remembered, so a missing font is looked for again next time.
    if let (Some(path), Some(entries)) = (cache_path, entries) {
        cache::store(path, &entries);
    }
    fonts
}

/// Family names to try for a slot, best first, with the weight each slot asks for.
fn candidates(slot: Slot) -> (Vec<String>, u16) {
    let bold = slot.is_bold();
    let japanese = matches!(slot, Slot::Japanese | Slot::JapaneseBold);
    debug_assert!(SLOTS.contains(&slot), "only the UI slots have candidates");
    let names: Vec<String> = if cfg!(target_os = "macos") {
        // The system UI font is SF (".SF NS"); Japanese UI text uses Hiragino Sans W3/W6.
        if japanese {
            vec!["Hiragino Sans".to_owned()]
        } else {
            vec![".SF NS".to_owned()]
        }
    } else if cfg!(target_os = "windows") {
        if japanese {
            vec!["Yu Gothic UI".to_owned(), "Meiryo UI".to_owned()]
        } else {
            vec!["Segoe UI".to_owned()]
        }
    } else {
        // fontconfig decides the desktop's sans-serif font; fall back to common families.
        let pattern = if japanese {
            "sans-serif:lang=ja"
        } else {
            "sans-serif"
        };
        fontconfig_family(pattern)
            .into_iter()
            .chain(
                ["Noto Sans CJK JP", "Noto Sans", "DejaVu Sans"]
                    .iter()
                    .map(|name| (*name).to_owned()),
            )
            .collect()
    };
    let weight = match (cfg!(target_os = "macos") && japanese, bold) {
        (true, false) => 300,
        (true, true) => 600,
        (false, false) => 400,
        (false, true) => 700,
    };
    (names, weight)
}

/// Asks fontconfig which family it substitutes for a pattern; `None` when it is unavailable.
fn fontconfig_family(pattern: &str) -> Option<String> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{family[0]}", pattern])
        .output()
        .ok()?;
    let family = String::from_utf8(output.stdout).ok()?;
    let family = family.trim();
    (output.status.success() && !family.is_empty()).then(|| family.to_owned())
}

/// Scans the installed fonts. Also returns the cache entries when every slot was found.
fn scan_system_fonts() -> (SystemFonts, Option<Vec<cache::Entry>>) {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let mut fonts = SystemFonts::default();
    let mut entries = Vec::new();
    for slot in SLOTS {
        let (names, weight) = candidates(slot);
        let found = names.iter().find_map(|name| {
            let query = fontdb::Query {
                families: &[fontdb::Family::Name(name)],
                weight: fontdb::Weight(weight),
                ..fontdb::Query::default()
            };
            let face = database.face(database.query(&query)?)?;
            let path = match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path.clone(),
                fontdb::Source::Binary(_) => return None,
            };
            let entry = cache::Entry::describe(slot, &path, face.index, name, None)?;
            let font = load_face(&entry, face.weight.0, weight)?;
            Some((
                font.clone(),
                cache::Entry {
                    variation_weight: font.variation_weight,
                    ..entry
                },
            ))
        });
        if let Some((font, entry)) = found {
            *fonts.slot_mut(slot) = Some(font);
            entries.push(entry);
        }
    }
    let complete = entries.len() == SLOTS.len();
    (fonts, complete.then_some(entries))
}

/// Reads one face. Bold comes from the `wght` axis when the file only has a lighter face.
fn load_face(entry: &cache::Entry, face_weight: u16, wanted: u16) -> Option<SystemFont> {
    let bytes = Arc::new(std::fs::read(&entry.path).ok()?);
    let mut font = SystemFont {
        bytes,
        index: entry.index,
        variation_weight: None,
    };
    if wanted >= 600 && face_weight < 600 {
        let data = egui_font_data(&font);
        let axis = data
            .variation_axes()
            .into_iter()
            .find(|axis| axis.tag == eframe::egui::epaint::text::Tag::new(b"wght"))?;
        font.variation_weight = Some(f32::from(wanted).clamp(axis.range.min, axis.range.max));
    }
    Some(font)
}

/// Builds egui's font data for a face, applying its weight axis when it has one.
pub(crate) fn egui_font_data(font: &SystemFont) -> eframe::egui::FontData {
    let blob: eframe::egui::epaint::text::Blob = font.bytes.clone();
    let mut data = eframe::egui::FontData::from_blob(blob, font.index);
    if let Some(weight) = font.variation_weight {
        data.tweak.coords = eframe::egui::epaint::text::VariationCoords::new([(b"wght", weight)]);
    }
    data
}

/// How far to move a fallback face down, as a fraction of the font size, so its baseline
/// meets the primary face's. egui centres a fallback face's line height on the primary one
/// instead of sharing the baseline, so a face with a large line gap, such as Hiragino Sans,
/// would sit about a quarter of the size too high beside SF.
pub(crate) fn baseline_shift(primary: &SystemFont, fallback: &SystemFont) -> Option<f32> {
    baseline_shift_between(
        (primary.bytes.as_slice(), primary.index),
        (fallback.bytes.as_slice(), fallback.index),
    )
}

/// The same shift for two faces given as file bytes and the face index inside the file.
pub(crate) fn baseline_shift_between(primary: (&[u8], u32), fallback: (&[u8], u32)) -> Option<f32> {
    Some(baseline_shift_from(
        vertical_metrics(primary)?,
        vertical_metrics(fallback)?,
    ))
}

/// The shift for two faces given as (ascent, line height), both in ems.
pub(crate) fn baseline_shift_from(primary: (f32, f32), fallback: (f32, f32)) -> f32 {
    let (primary_ascent, primary_height) = primary;
    let (fallback_ascent, fallback_height) = fallback;
    (primary_ascent - fallback_ascent) - 0.5 * (primary_height - fallback_height)
}

/// Ascent and line height in ems, read the way egui reads them: unscaled, default location.
fn vertical_metrics((bytes, index): (&[u8], u32)) -> Option<(f32, f32)> {
    use skrifa::MetadataProvider as _;
    let face = skrifa::FontRef::from_index(bytes, index).ok()?;
    let metrics = face.metrics(
        skrifa::instance::Size::unscaled(),
        skrifa::instance::LocationRef::default(),
    );
    let units = f32::from(metrics.units_per_em);
    (units > 0.0).then(|| {
        (
            metrics.ascent / units,
            (metrics.ascent - metrics.descent + metrics.leading) / units,
        )
    })
}
