use super::*;
use std::fs;

/// The bundled fonts and the tests' Inter stand in for installed ones: their family names,
/// as fontdb reads them.
const NOTO: &str = "Noto Sans CJK JP";
const INTER: &str = "Inter";

/// Creates an empty folder of its own for one test.
fn test_directory(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("texcel-sheet-font-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create the test folder");
    directory
}

/// Copies fonts into the folder and returns a database of just those files. Inter, a variable
/// family, is kept with the tests because the app does not bundle it.
fn database_of(directory: &Path, files: &[&str]) -> fontdb::Database {
    let mut database = fontdb::Database::new();
    for file in files {
        let target = directory.join(file);
        let folder = if file.starts_with("Inter") {
            "tests/fonts"
        } else {
            "assets/fonts"
        };
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(folder)
                .join(file),
            &target,
        )
        .expect("copy a test font");
        database
            .load_font_file(&target)
            .expect("load the copied font");
    }
    database
}

#[test]
// Settings lists each family once, in alphabetical order whatever the case, without the OS's
// hidden fonts whose names start with a dot.
fn family_names_are_sorted_once_each() {
    let directory = test_directory("names");
    let database = database_of(
        &directory,
        &[
            "NotoSansCJKjp-Regular.otf",
            "NotoSansCJKjp-Bold.otf",
            "Inter-Variable.ttf",
        ],
    );
    assert_eq!(family_names(&database), [INTER, NOTO]);
    let _ = fs::remove_dir_all(directory);
}

#[test]
// A family with a bold face uses it for bold; a variable family takes bold from its weight
// axis; the cache written for either loads the same faces without a scan.
fn family_faces_are_found_and_cached() {
    let directory = test_directory("faces");
    let database = database_of(
        &directory,
        &[
            "NotoSansCJKjp-Regular.otf",
            "NotoSansCJKjp-Bold.otf",
            "Inter-Variable.ttf",
        ],
    );
    let (noto, file) = find_family(&database, NOTO).expect("the family is installed");
    let bold = noto.bold.as_ref().expect("Noto has a bold face");
    assert!(
        bold.bytes.len() != noto.regular.bytes.len(),
        "bold is its own file"
    );
    assert_eq!(
        file.bold.as_ref().unwrap().path,
        directory.join("NotoSansCJKjp-Bold.otf")
    );

    let (inter, file) = find_family(&database, INTER).expect("Inter is installed");
    let bold = inter
        .bold
        .as_ref()
        .expect("bold comes from the weight axis");
    assert_eq!(bold.variation_weight, Some(700.0));

    // The families share the one font cache with the UI's slots, which they leave alone.
    let cache_path = directory.join("system-fonts.json");
    let ui_slots = super::super::SLOTS
        .iter()
        .map(|slot| {
            cache::Entry::describe(*slot, &directory.join("Inter-Variable.ttf"), 0, INTER, None)
                .expect("describe")
        })
        .collect::<Vec<_>>();
    cache::store(&cache_path, &ui_slots);
    cache::store_sheet_family(&cache_path, file);
    let cached = load_cache(&cache_path, INTER).expect("the cache is valid");
    assert_eq!(cached.bold.unwrap().variation_weight, Some(700.0));
    // The cache answers only for the families it recorded.
    assert!(load_cache(&cache_path, NOTO).is_none());
    assert!(cache::load(&cache_path).is_some(), "the UI slots are kept");
    // Writing the UI slots again keeps the sheet family.
    cache::store(&cache_path, &ui_slots);
    assert!(load_cache(&cache_path, INTER).is_some());
    assert!(find_family(&database, "Missing Sans").is_none());
    let _ = fs::remove_dir_all(directory);
}

#[test]
// A family whose only face is regular has no bold to offer; bold text then uses the regular.
fn a_family_without_bold_offers_none() {
    let directory = test_directory("no-bold");
    let database = database_of(&directory, &["NotoSansCJKjp-Regular.otf"]);
    let (faces, file) = find_family(&database, NOTO).expect("the family is installed");
    assert!(faces.bold.is_none());
    assert!(file.bold.is_none());
    let _ = fs::remove_dir_all(directory);
}

#[test]
// Source editing offers only monospace families: Noto Sans Mono CJK JP is one, while Noto
// Sans CJK JP and Inter are proportional.
fn monospace_families_are_told_apart_by_their_letter_widths() {
    let directory = test_directory("monospace");
    let database = database_of(
        &directory,
        &[
            "NotoSansCJKjp-Regular.otf",
            "NotoSansMonoCJKjp-Regular.otf",
            "Inter-Variable.ttf",
        ],
    );
    assert!(is_monospace_family(&database, "Noto Sans Mono CJK JP"));
    assert!(!is_monospace_family(&database, NOTO));
    assert!(!is_monospace_family(&database, INTER));
    assert!(!is_monospace_family(&database, "Missing Mono"));
    let _ = fs::remove_dir_all(directory);
}
