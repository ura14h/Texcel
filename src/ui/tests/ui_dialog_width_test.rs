use super::*;
use egui_kittest::{
    Harness,
    kittest::{By, Queryable},
};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

// A full-HD-like window, where dialogs used to stretch to their old maximum widths.
const WIDE_WINDOW: [f32; 2] = [1600.0, 1000.0];
// Space the sheet tabs and status bar take at the bottom of the window.
const FOOTER_HEIGHT: f32 = 70.0;

/// Opens an empty document in a wide window with the given language.
fn wide_harness(language: crate::i18n::Language) -> Harness<'static, TexcelApp> {
    let mut harness = Harness::builder()
        .with_size(WIDE_WINDOW)
        .build_eframe(|creation| TexcelApp::new_with_settings_path(creation, None));
    let ctx = harness.ctx.clone();
    harness.state_mut().language = language;
    crate::i18n::set_context_language(&ctx, language);
    harness.step();
    harness
}

/// Measures a dialog from its title's left edge to its rightmost action button.
fn dialog_width(harness: &Harness<'_, TexcelApp>, title: &str) -> f32 {
    let title_rect = harness
        .query_all(By::new().label(title))
        .next()
        .unwrap_or_else(|| panic!("dialog {title:?} is shown"))
        .rect();
    let right = harness
        .query_all(By::new().role(egui::Role::Button))
        .map(|node| node.rect())
        .filter(|rect| {
            rect.top() > title_rect.bottom() && rect.bottom() < WIDE_WINDOW[1] - FOOTER_HEIGHT
        })
        .map(|rect| rect.right())
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(right.is_finite(), "dialog {title:?} has action buttons");
    right - title_rect.left()
}

/// Shows each dialog the evaluation named, plus the sort dialog, and returns its width.
fn show_dialogs(
    language: crate::i18n::Language,
    mut each: impl FnMut(&str, &mut Harness<'static, TexcelApp>, f32),
) {
    let text = |key| crate::i18n::text(language, key);

    // Save As with its format and content choices.
    let mut harness = wide_harness(language);
    let document_id = harness.state().workspace.active_document.unwrap();
    harness.state_mut().export_dialog = Some(ExportDialogState {
        document_id,
        options: ExportOptions {
            format: ExportFormat::Csv,
            scope: ExportScope::AllTables,
            formulas: FormulaOutput::Formula,
            modifiers: ModifierOutput::Convert,
            markdown_header: MarkdownHeader::UseFirstRow,
        },
        save_intent: None,
    });
    harness.step();
    harness.step();
    let width = dialog_width(&harness, &text("export-settings-title"));
    each("save-as", &mut harness, width);

    // Copy with Options and Paste Special share Save As's label column and choices.
    let mut harness = wide_harness(language);
    harness.state_mut().copy_options_dialog = Some(CopyOptionsDialog::default());
    harness.step();
    harness.step();
    let width = dialog_width(&harness, &text("dialog-copy-options-title"));
    each("copy-options", &mut harness, width);
    let mut harness = wide_harness(language);
    harness.state_mut().paste_special_dialog = Some(crate::clipboard::PasteOptions::default());
    harness.step();
    harness.step();
    let width = dialog_width(&harness, &text("dialog-paste-special-title"));
    each("paste-special", &mut harness, width);

    // CSV import settings with a preview of the chosen delimiter.
    let mut harness = wide_harness(language);
    let document_id = harness.state().workspace.active_document.unwrap();
    let preview = (0..4)
        .map(|row| (0..6).map(|column| format!("r{row}c{column}")).collect())
        .collect();
    harness.state_mut().pending_csv_opens.insert(
        document_id,
        PendingCsvOpen {
            path: PathBuf::from("settings.csv"),
            encoding: EncodingChoice::Auto,
            delimiter: None,
            prompt: Some(CsvLoadPrompt::Settings(CsvLoadSettingsPrompt {
                candidates: vec![',', ';', '\t'],
                delimiter_text: ";".to_owned(),
                previews: BTreeMap::from([(';', preview)]),
                selected_encoding: EncodingChoice::Auto,
                needs_encoding: false,
                error: None,
            })),
            job_id: 91,
            retry_submission: None,
        },
    );
    harness.step();
    harness.step();
    let width = dialog_width(&harness, &text("dialog-csv-settings-title"));
    each("csv-settings", &mut harness, width);

    // The import report with entries in its list.
    let mut harness = wide_harness(language);
    let document_id = harness.state().workspace.active_document.unwrap();
    let entries = [
        crate::conversion_report::ConversionClass::Retained,
        crate::conversion_report::ConversionClass::Converted,
        crate::conversion_report::ConversionClass::Omitted,
    ]
    .into_iter()
    .map(|class| {
        crate::conversion_report::ConversionEntry::new(
            class,
            Some(0),
            Some("Sheet1".to_owned()),
            Some("A1:C3".to_owned()),
            "Cell styles are not imported into Markdown.",
        )
    })
    .collect();
    harness.state_mut().active_import_report = Some((
        document_id,
        Arc::new(crate::conversion_report::ImportReport::new(
            "book.xlsx",
            chrono::Utc::now(),
            "XLSX",
            entries,
        )),
    ));
    harness.step();
    harness.step();
    let title = crate::i18n::Message::new("dialog-report-title-import")
        .with_text("format", "XLSX")
        .resolve(language);
    let width = dialog_width(&harness, &title);
    each("import-report", &mut harness, width);

    // The sort dialog, whose key rows are the widest data edit controls; its own limit keeps
    // a row with the remove button inside the dialog.
    let mut harness = wide_harness(language);
    harness
        .state_mut()
        .start_data_edit_dialog(DataEditKind::SortRows);
    // A second key adds the remove button, the widest form of a key row.
    let dialog = harness.state_mut().data_edit_dialog.as_mut().unwrap();
    let key = dialog.sort_keys[0].clone();
    dialog.sort_keys.push(key);
    harness.step();
    harness.step();
    let width = dialog_width(&harness, &text("dialog-data-sort-title"));
    each("sort", &mut harness, width);
}

#[test]
// The Save As, CSV import settings, and import report dialogs once filled 760 to 840 points
// of a wide window; they stay within about two thirds of that.
fn dialogs_stay_narrow_in_a_wide_window() {
    for language in [
        crate::i18n::Language::English,
        crate::i18n::Language::Japanese,
    ] {
        show_dialogs(language, |name, harness, width| {
            let limit = match name {
                "save-as" | "csv-settings" => 760.0 * 2.0 / 3.0,
                "import-report" => 840.0 * 2.0 / 3.0,
                _ => 600.0,
            };
            assert!(
                width <= limit,
                "{name} is {width} points wide in {language:?}, more than {limit}"
            );
            if matches!(name, "save-as" | "copy-options" | "paste-special") {
                // The choices start just after the label column, not 180 points in.
                let label = crate::i18n::text(language, "option-format-label");
                let label_right = harness
                    .query_all(By::new().label(&label))
                    .map(|node| node.rect().right())
                    .fold(f32::NEG_INFINITY, f32::max);
                let choices_left = harness
                    .query_all(By::new().role(egui::Role::RadioButton))
                    .map(|node| node.rect().left())
                    .fold(f32::INFINITY, f32::min);
                let gap = choices_left - label_right;
                assert!(
                    (16.0..=40.0).contains(&gap),
                    "{name}'s choices start {gap} points after its labels in {language:?}"
                );
            }
            if name == "sort" {
                // The key row ends with the remove button, inside the actions' right edge.
                let button_right = |label: &str| {
                    harness
                        .query_all(By::new().role(egui::Role::Button).label(label))
                        .map(|node| node.rect().right())
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                // The platform orders the actions, so the rightmost one differs by OS.
                let actions_right = [
                    "action-apply-diff",
                    "dialog-data-create-preview",
                    "action-close",
                ]
                .map(|key| button_right(&crate::i18n::text(language, key)))
                .into_iter()
                .fold(f32::NEG_INFINITY, f32::max);
                assert!(
                    button_right("−") <= actions_right,
                    "a sort key row fits the dialog in {language:?}"
                );
            }
        });
    }
}

#[test]
#[ignore = "needs an available GPU adapter for raster output"]
// Saves the narrowed dialogs for review in both languages.
fn render_narrowed_dialogs() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("kittest-renders");
    fs::create_dir_all(&directory).expect("create raster output directory");
    for (language, suffix) in [
        (crate::i18n::Language::English, "en"),
        (crate::i18n::Language::Japanese, "ja"),
    ] {
        show_dialogs(language, |name, harness, _| {
            let rendered = catch_unwind(AssertUnwindSafe(|| harness.render()))
                .expect("kittest renderer is available")
                .expect("kittest frame renders");
            rendered
                .save(directory.join(format!("dialog-{name}-{suffix}.png")))
                .expect("save raster output");
        });
    }
}
