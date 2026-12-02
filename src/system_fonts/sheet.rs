//! Finds the faces of the installed font family chosen for the sheet, and lists the installed
//! families for Settings. Both run on worker threads. The faces found are remembered in
//! `sheet-font.json`, so the next launch reads only those files instead of every font.

use super::cache::{self, Entry};
use super::{Slot, SystemFont, load_face};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[cfg(test)]
#[path = "sheet_test.rs"]
mod tests;

/// Raised whenever the cache layout changes, so old answers are dropped.
const SHEET_CACHE_VERSION: u32 = 1;

/// The regular and bold faces of one installed family. Bold is `None` when the family has
/// no bold face and no weight axis; the regular face then draws bold text too.
#[derive(Clone)]
pub struct SheetFontFaces {
    pub(crate) regular: SystemFont,
    pub(crate) bold: Option<SystemFont>,
}

/// The cache file: the family it describes and where its faces were found.
#[derive(Debug, Deserialize, Serialize)]
struct SheetCacheFile {
    version: u32,
    family: String,
    regular: Entry,
    bold: Option<Entry>,
}

/// Receives the faces of one family from the background search.
pub struct SheetFontLoader {
    family: String,
    receiver: Receiver<Option<Arc<SheetFontFaces>>>,
}

impl SheetFontLoader {
    /// Starts looking for `family` on its own thread. `cache` is where found faces are kept.
    pub fn start(family: String, cache: Option<PathBuf>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        let wanted = family.clone();
        // If the thread cannot start, the dropped sender makes `poll` report a missing font.
        let _ = std::thread::Builder::new()
            .name("texcel-sheet-font".to_owned())
            .spawn(move || {
                let _ = sender.send(resolve_sheet_font(&wanted, cache.as_deref()).map(Arc::new));
            });
        Self { family, receiver }
    }

    /// The family this loader looks for.
    pub fn family(&self) -> &str {
        &self.family
    }

    /// `None` while the search runs; then the faces, or `Some(None)` for a missing family.
    pub fn poll(&self) -> Option<Option<Arc<SheetFontFaces>>> {
        match self.receiver.try_recv() {
            Ok(faces) => Some(faces),
            Err(TryRecvError::Disconnected) => Some(None),
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// Receives the names of the installed font families from the background scan.
pub struct FontFamilyListLoader {
    receiver: Receiver<Vec<String>>,
}

impl FontFamilyListLoader {
    /// Starts listing the installed families on their own thread.
    pub fn start() -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        let _ = std::thread::Builder::new()
            .name("texcel-font-families".to_owned())
            .spawn(move || {
                let mut database = fontdb::Database::new();
                database.load_system_fonts();
                let _ = sender.send(family_names(&database));
            });
        Self { receiver }
    }

    /// `None` while the scan runs; then the sorted family names (empty if it stopped).
    pub fn poll(&self) -> Option<Vec<String>> {
        match self.receiver.try_recv() {
            Ok(names) => Some(names),
            Err(TryRecvError::Disconnected) => Some(Vec::new()),
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// The sheet font cache file beside the settings file.
pub fn sheet_font_cache_path() -> Option<PathBuf> {
    Some(
        crate::settings::app_settings_path()?
            .parent()?
            .join("sheet-font.json"),
    )
}

/// Lists each installed family once by its first (English) name, sorted alphabetically.
/// Names that start with a dot are the OS's hidden UI fonts, which apps do not offer.
pub(crate) fn family_names(database: &fontdb::Database) -> Vec<String> {
    let mut names = database
        .faces()
        .filter_map(|face| {
            face.families
                .first()
                .map(|(name, _)| name.trim().to_owned())
        })
        .filter(|name| !name.is_empty() && !name.starts_with('.'))
        .collect::<Vec<_>>();
    names.sort_by(|left, right| {
        left.to_lowercase()
            .cmp(&right.to_lowercase())
            .then_with(|| left.cmp(right))
    });
    names.dedup();
    names
}

/// Loads the family from a valid cache; otherwise scans the installed fonts and rewrites it.
fn resolve_sheet_font(family: &str, cache_path: Option<&Path>) -> Option<SheetFontFaces> {
    if let Some(faces) = cache_path.and_then(|path| load_cache(path, family)) {
        return Some(faces);
    }
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let (faces, file) = find_family(&database, family)?;
    if let Some(path) = cache_path {
        cache::write_json(path, &file);
    }
    Some(faces)
}

/// Reads the cached faces when the cache names this family and its files are unchanged.
fn load_cache(path: &Path, family: &str) -> Option<SheetFontFaces> {
    if std::fs::metadata(path).ok()?.len() > cache::MAX_CACHE_BYTES {
        return None;
    }
    let file: SheetCacheFile = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if file.version != SHEET_CACHE_VERSION || file.family != family {
        return None;
    }
    let regular = cache::load_entry(&file.regular)?;
    let bold = match &file.bold {
        Some(entry) => Some(cache::load_entry(entry)?),
        None => None,
    };
    Some(SheetFontFaces { regular, bold })
}

/// Finds the regular and bold faces of `family` among the installed fonts.
fn find_family(
    database: &fontdb::Database,
    family: &str,
) -> Option<(SheetFontFaces, SheetCacheFile)> {
    let (regular, regular_entry) = find_face(database, family, Slot::SheetRegular, 400)?;
    let bold = find_face(database, family, Slot::SheetBold, 700);
    // A bold query that only finds the regular face again has no bold to offer.
    let bold = bold.filter(|(_, entry)| {
        entry.path != regular_entry.path
            || entry.index != regular_entry.index
            || entry.variation_weight.is_some()
    });
    let file = SheetCacheFile {
        version: SHEET_CACHE_VERSION,
        family: family.to_owned(),
        regular: regular_entry,
        bold: bold.as_ref().map(|(_, entry)| entry.clone()),
    };
    Some((
        SheetFontFaces {
            regular,
            bold: bold.map(|(face, _)| face),
        },
        file,
    ))
}

/// Finds the face of `family` nearest to `weight` and reads it.
fn find_face(
    database: &fontdb::Database,
    family: &str,
    slot: Slot,
    weight: u16,
) -> Option<(SystemFont, Entry)> {
    let query = fontdb::Query {
        families: &[fontdb::Family::Name(family)],
        weight: fontdb::Weight(weight),
        ..fontdb::Query::default()
    };
    let face = database.face(database.query(&query)?)?;
    let path = match &face.source {
        fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path.clone(),
        fontdb::Source::Binary(_) => return None,
    };
    let entry = Entry::describe(slot, &path, face.index, family, None)?;
    let font = load_face(&entry, face.weight.0, weight)?;
    let entry = Entry {
        variation_weight: font.variation_weight,
        ..entry
    };
    Some((font, entry))
}
