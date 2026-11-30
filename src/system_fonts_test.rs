use super::*;
use std::fs;

/// A bundled font stands in for an OS font file; its family is "Noto Sans CJK JP".
const FAMILY: &str = "Noto Sans CJK JP";

/// Creates an empty folder of its own for one test.
fn test_directory(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("texcel-system-fonts-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create the test folder");
    directory
}

/// Copies the bundled font into the folder and caches it for all four slots.
fn cached_font(directory: &Path) -> (PathBuf, PathBuf) {
    let font = directory.join("font.otf");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/NotoSansCJKjp-Regular.otf"),
        &font,
    )
    .expect("copy the bundled font");
    let entries: Vec<_> = SLOTS
        .iter()
        .map(|slot| cache::Entry::describe(*slot, &font, 0, FAMILY, None).expect("describe"))
        .collect();
    let cache_path = directory.join("system-fonts.json");
    cache::store(&cache_path, &entries);
    (font, cache_path)
}

/// Rewrites the cache file after changing its decoded contents.
fn edit_cache(cache_path: &Path, edit: impl FnOnce(&mut cache::CacheFile)) {
    let mut file: cache::CacheFile =
        serde_json::from_slice(&fs::read(cache_path).expect("read the cache")).expect("parse");
    edit(&mut file);
    fs::write(cache_path, serde_json::to_vec(&file).expect("encode")).expect("write the cache");
}

#[test]
// Verify that an unchanged cache loads every slot without scanning the installed fonts.
fn valid_cache_loads_every_slot() {
    let directory = test_directory("valid");
    let (_, cache_path) = cached_font(&directory);
    let fonts = cache::load(&cache_path).expect("the cache is valid");
    for font in [
        &fonts.latin,
        &fonts.latin_bold,
        &fonts.japanese,
        &fonts.japanese_bold,
    ] {
        let font = font.as_ref().expect("every slot is filled");
        assert_eq!(font.index, 0);
        assert!(!font.bytes.is_empty());
    }
    let _ = fs::remove_dir_all(directory);
}

#[test]
// Verify that each kind of change sends startup back to a full scan instead of a stale font.
fn changed_cache_or_font_file_is_not_trusted() {
    let directory = test_directory("changed");
    let (font, cache_path) = cached_font(&directory);

    edit_cache(&cache_path, |file| file.version += 1);
    assert!(cache::load(&cache_path).is_none(), "another table version");

    cached_font(&directory);
    edit_cache(&cache_path, |file| {
        file.entries[0].family = "Other".to_owned()
    });
    assert!(
        cache::load(&cache_path).is_none(),
        "the file names another family"
    );

    cached_font(&directory);
    edit_cache(&cache_path, |file| {
        file.entries.pop();
    });
    assert!(cache::load(&cache_path).is_none(), "a slot is missing");

    cached_font(&directory);
    edit_cache(&cache_path, |file| file.entries[1].slot = Slot::Latin);
    assert!(cache::load(&cache_path).is_none(), "a slot appears twice");

    cached_font(&directory);
    let earlier = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&font)
        .and_then(|file| file.set_modified(earlier))
        .expect("change the modification time");
    assert!(
        cache::load(&cache_path).is_none(),
        "the font file was modified"
    );

    cached_font(&directory);
    fs::write(&font, b"not a font").expect("replace the font");
    assert!(
        cache::load(&cache_path).is_none(),
        "the font file changed size"
    );

    cached_font(&directory);
    fs::remove_file(&font).expect("remove the font");
    assert!(cache::load(&cache_path).is_none(), "the font file is gone");

    fs::write(&cache_path, b"{ broken").expect("break the cache");
    assert!(cache::load(&cache_path).is_none(), "the cache is not JSON");
    assert!(cache::load(&directory.join("missing.json")).is_none());
    let _ = fs::remove_dir_all(directory);
}

#[test]
// Verify that the loader waits while the search runs and falls back when the search stops.
fn loader_waits_then_falls_back_when_the_search_stops() {
    let (sender, receiver) = mpsc::sync_channel(1);
    let loader = SystemFontLoader::from_receiver(receiver);
    assert!(loader.poll().is_none(), "the search is still running");
    drop(sender);
    let fonts = loader.poll().expect("a stopped search gives no OS fonts");
    assert!(fonts.latin.is_none() && fonts.japanese.is_none());
}

#[test]
// Verify the baseline shift with the measured metrics of SF and Hiragino Sans W3: Hiragino's
// half-em line gap would put it a quarter of the size too high beside SF.
fn baseline_shift_lowers_a_face_with_a_large_line_gap() {
    let sf = (1980.0 / 2048.0, (1980.0 + 432.0) / 2048.0);
    let hiragino = (0.88, 0.88 + 0.12 + 0.5);
    let shift = baseline_shift_from(sf, hiragino);
    assert!((shift - 0.248).abs() < 0.001, "{shift}");
    assert_eq!(baseline_shift_from(hiragino, hiragino), 0.0);
}
