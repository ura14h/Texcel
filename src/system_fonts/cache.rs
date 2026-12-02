//! Remembers which files held the OS fonts. An entry is trusted only while its file keeps the
//! same size and modification time and still names the same family.

use super::{SLOTS, Slot, SystemFont, SystemFonts};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

/// Raised whenever the family-name table in `candidates` changes, so old answers are dropped.
pub(super) const CACHE_VERSION: u32 = 1;
/// A cache larger than this is not a file Texcel wrote.
pub(super) const MAX_CACHE_BYTES: u64 = 64 * 1024;

/// The cache file: the table version and one entry per slot.
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct CacheFile {
    pub(super) version: u32,
    pub(super) entries: Vec<Entry>,
}

/// Where one slot's face was found, with the file facts that show it is unchanged.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct Entry {
    pub(super) slot: Slot,
    pub(super) path: PathBuf,
    pub(super) index: u32,
    pub(super) family: String,
    pub(super) variation_weight: Option<f32>,
    pub(super) size: u64,
    pub(super) modified_secs: u64,
    pub(super) modified_nanos: u32,
}

impl Entry {
    /// Records a face together with its file's current size and modification time.
    pub(super) fn describe(
        slot: Slot,
        path: &Path,
        index: u32,
        family: &str,
        variation_weight: Option<f32>,
    ) -> Option<Self> {
        let (size, modified_secs, modified_nanos) = file_facts(path)?;
        Some(Self {
            slot,
            path: path.to_owned(),
            index,
            family: family.to_owned(),
            variation_weight,
            size,
            modified_secs,
            modified_nanos,
        })
    }
}

/// Size and modification time of a file, or `None` when it cannot be read.
fn file_facts(path: &Path) -> Option<(u64, u64, u32)> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((metadata.len(), modified.as_secs(), modified.subsec_nanos()))
}

/// Loads the fonts named by a valid cache; `None` sends the caller back to a full scan.
pub(super) fn load(path: &Path) -> Option<SystemFonts> {
    if std::fs::metadata(path).ok()?.len() > MAX_CACHE_BYTES {
        return None;
    }
    let file: CacheFile = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if file.version != CACHE_VERSION || file.entries.len() != SLOTS.len() {
        return None;
    }
    let mut fonts = SystemFonts::default();
    for slot in SLOTS {
        let mut matching = file.entries.iter().filter(|entry| entry.slot == slot);
        let entry = matching.next()?;
        if matching.next().is_some() {
            return None;
        }
        *fonts.slot_mut(slot) = Some(load_entry(entry)?);
    }
    Some(fonts)
}

/// Reads one cached face after checking that its file and family are unchanged.
pub(super) fn load_entry(entry: &Entry) -> Option<SystemFont> {
    let (size, secs, nanos) = file_facts(&entry.path)?;
    if (size, secs, nanos) != (entry.size, entry.modified_secs, entry.modified_nanos) {
        return None;
    }
    let bytes = Arc::new(std::fs::read(&entry.path).ok()?);
    let mut database = fontdb::Database::new();
    database.load_font_source(fontdb::Source::Binary(bytes.clone()));
    let named = database.faces().any(|face| {
        face.index == entry.index
            && face
                .families
                .iter()
                .any(|(family, _)| *family == entry.family)
    });
    named.then_some(SystemFont {
        bytes,
        index: entry.index,
        variation_weight: entry.variation_weight,
    })
}

/// Writes the cache. A failure only means the next launch scans again.
pub(super) fn store(path: &Path, entries: &[Entry]) {
    write_json(
        path,
        &CacheFile {
            version: CACHE_VERSION,
            entries: entries.to_vec(),
        },
    );
}

/// Writes a cache file as JSON. A failure only means the next launch scans again.
pub(super) fn write_json(path: &Path, file: &impl Serialize) {
    let Ok(bytes) = serde_json::to_vec_pretty(file) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Write beside the target and rename, so a crash never leaves half a file behind.
    let temporary = path.with_extension("json.tmp");
    if std::fs::write(&temporary, bytes).is_ok() && std::fs::rename(&temporary, path).is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
}
