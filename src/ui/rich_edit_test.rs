use super::*;
use egui_kittest::{
    Harness,
    kittest::{By, Queryable},
};

use super::scenario_tests as scenario;

// Starts the app and types `text` into A1 of the new Markdown document, in live editing.
fn typing_harness(text: &str) -> (scenario::ScenarioDirectory, Harness<'static, TexcelApp>) {
    let directory = scenario::ScenarioDirectory::new();
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::click_cell(&mut harness, "A1");
    scenario::send_event(&mut harness, egui::Event::Text(text.to_owned()));
    // The editor opens on the frame after the first typed text.
    harness.step();
    assert!(
        harness.state().edit.rich.is_some(),
        "live editing uses styled text"
    );
    (directory, harness)
}

// Returns the height of the open text editor from its last drawn response.
fn editor_height(harness: &Harness<'_, TexcelApp>) -> f32 {
    let app = harness.state();
    let id = editor_id(app.edit_document_id.unwrap(), app.edit.session_id);
    harness
        .ctx
        .read_response(id)
        .expect("an editor is open")
        .rect
        .height()
}

// Returns the top of a grid cell found by its accessible label.
fn cell_top(harness: &Harness<'_, TexcelApp>, label: &str) -> f32 {
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains(label))
        .next()
        .expect("the cell is visible")
        .rect()
        .min
        .y
}

// Selects the last `count` characters with Shift+Left.
fn select_back(harness: &mut Harness<'_, TexcelApp>, count: usize) {
    for _ in 0..count {
        scenario::send_event(
            harness,
            scenario::key_event(Key::ArrowLeft, egui::Modifiers::SHIFT),
        );
    }
}

#[test]
// Alt+Enter puts a real line break in the cell editor, which grows to show it.
fn alt_enter_breaks_the_line_in_the_cell_editor() {
    let (_directory, mut harness) = typing_harness("ab");
    let one_line = editor_height(&harness);
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Enter, egui::Modifiers::ALT),
    );
    scenario::send_event(&mut harness, egui::Event::Text("cd".to_owned()));
    assert_eq!(harness.state().edit.editor_text(), "ab\ncd");
    assert_eq!(harness.state().edit.buffer, "ab<br>cd");
    assert!(editor_height(&harness) > one_line + 4.0);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
// Insert > Insert Line Break works only while text is entered, and breaks the line at the
// caret as Alt+Enter does.
fn the_insert_line_break_menu_breaks_the_line_at_the_caret() {
    let (_directory, mut harness) = typing_harness("ab");
    let run = |harness: &mut Harness<'static, TexcelApp>| {
        let target = harness.state().native_action_target(&harness.ctx, false);
        harness.state_mut().native_menu_events_for_test =
            vec![crate::native_menu::NativeMenuEvent {
                id: "insert.line_break".to_owned(),
                recent_path: None,
                target,
            }];
        harness.step();
    };
    run(&mut harness);
    scenario::send_event(&mut harness, egui::Event::Text("cd".to_owned()));
    assert_eq!(harness.state().edit.editor_text(), "ab\ncd");

    // Without text being entered there is nowhere to put a line break.
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Enter, egui::Modifiers::NONE),
    );
    assert!(!harness.state().edit.is_editing());
    run(&mut harness);
    assert!(
        !harness.state().edit.is_editing(),
        "the menu does not start an entry"
    );
}

#[test]
// A grown cell editor is outlined as a whole: no selection line crosses its lines of text.
fn selection_outline_follows_the_grown_cell_editor() {
    let (_directory, mut harness) = typing_harness("ab");
    for _ in 0..2 {
        scenario::send_event(
            &mut harness,
            scenario::key_event(Key::Enter, egui::Modifiers::ALT),
        );
    }
    harness.step();
    let app = harness.state();
    let id = editor_id(app.edit_document_id.unwrap(), app.edit.session_id);
    let editor = harness
        .ctx
        .read_response(id)
        .expect("the editor is open")
        .rect;
    let outline = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals).selection;
    let horizontal_outline = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(band)
                if band.fill == outline
                    && band.rect.width() > band.rect.height()
                    && band.rect.left() < editor.right()
                    && band.rect.right() > editor.left() =>
            {
                Some(band.rect.center().y)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        horizontal_outline
            .iter()
            .all(|y| *y < editor.top() + 2.0 || *y > editor.bottom() - 2.0),
        "an outline crosses the editor: {horizontal_outline:?} in {editor:?}"
    );
    assert!(
        horizontal_outline
            .iter()
            .any(|y| *y > editor.bottom() - 2.0),
        "the outline closes below the editor"
    );
}

#[test]
// The formula bar editor grows down over the sheet; the bar and the grid stay where they are.
fn formula_bar_editor_grows_over_the_sheet() {
    let (_directory, mut harness) = typing_harness("ab");
    harness
        .state_mut()
        .edit
        .switch_target(crate::document::EditTarget::FormulaBar);
    harness.state_mut().request_editor_focus = true;
    harness.step();
    harness.step();
    let one_line = editor_height(&harness);
    let grid_top = cell_top(&harness, "B2");
    for _ in 0..2 {
        scenario::send_event(
            &mut harness,
            scenario::key_event(Key::Enter, egui::Modifiers::ALT),
        );
    }
    assert_eq!(harness.state().edit.editor_text(), "ab\n\n");
    assert!(editor_height(&harness) > one_line);
    assert_eq!(cell_top(&harness, "B2"), grid_top, "the grid does not move");
}

#[test]
// While the formula bar edits a new cell, the cell shows the line breaks, not `<br>`.
fn formula_bar_edit_preview_of_a_new_cell_shows_line_breaks() {
    let directory = scenario::ScenarioDirectory::new();
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::click_cell(&mut harness, "B3");
    scenario::send_event(&mut harness, egui::Event::Text("x".to_owned()));
    harness.step();
    harness
        .state_mut()
        .edit
        .switch_target(crate::document::EditTarget::FormulaBar);
    harness.state_mut().request_editor_focus = true;
    harness.step();
    harness.step();
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Enter, egui::Modifiers::ALT),
    );
    scenario::send_event(&mut harness, egui::Event::Text("y".to_owned()));
    harness.step();
    assert_eq!(harness.state().edit.buffer, "x<br>y");
    let painted_br = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.job.text.contains("<br>"))
    });
    assert!(!painted_br, "no painted text shows the <br> source");
}

#[test]
// Bold on a selection is real formatting; undo and redo while editing step the formatting.
fn bold_selection_is_formatting_and_undoes_while_editing() {
    let (_directory, mut harness) = typing_harness("abcd");
    select_back(&mut harness, 2);
    let command = scenario::command_modifiers(&harness.ctx);
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    assert_eq!(harness.state().edit.editor_text(), "abcd");
    assert_eq!(harness.state().edit.buffer, "ab**cd**");
    scenario::send_event(&mut harness, scenario::key_event(Key::Z, command));
    assert_eq!(harness.state().edit.buffer, "abcd");
    assert!(harness.state().edit.is_editing());
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Z, command | egui::Modifiers::SHIFT),
    );
    assert_eq!(harness.state().edit.buffer, "ab**cd**");
}

#[test]
// Typed Markdown syntax stays text and is escaped in the saved source.
fn typed_markers_are_text() {
    let (_directory, harness) = typing_harness("**x**");
    assert_eq!(harness.state().edit.editor_text(), "**x**");
    assert_eq!(harness.state().edit.buffer, r"\*\*x\*\*");
}

#[test]
// Switching to source editing mid-edit shows the Markdown, and back shows the formatting.
fn display_mode_switch_keeps_the_draft() {
    let (_directory, mut harness) = typing_harness("ab");
    select_back(&mut harness, 1);
    let command = scenario::command_modifiers(&harness.ctx);
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    assert_eq!(harness.state().edit.buffer, "a**b**");
    let document_id = harness.state().edit_document_id.unwrap();
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .display_mode = crate::document::DocumentDisplayMode::Source;
    harness.step();
    assert!(harness.state().edit.rich.is_none());
    assert_eq!(harness.state().edit.editor_text(), "a**b**");
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .display_mode = crate::document::DocumentDisplayMode::Live;
    harness.step();
    assert_eq!(harness.state().edit.editor_text(), "ab");
    assert!(harness.state().edit.rich.as_ref().unwrap().text.styles[1].bold);
}

#[test]
// A committed styled edit is saved as Markdown and undone as one cell change.
fn committed_formatting_is_one_document_undo() {
    let directory = scenario::ScenarioDirectory::new();
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::click_cell(&mut harness, "A1");
    let document_id = harness.state().workspace.active_document.unwrap();
    let before = scenario::cell_text(harness.state(), document_id, CellAddress::default());
    scenario::send_event(&mut harness, egui::Event::Text("ab".to_owned()));
    select_back(&mut harness, 2);
    let command = scenario::command_modifiers(&harness.ctx);
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Enter, egui::Modifiers::NONE),
    );
    assert!(!harness.state().edit.is_editing());
    assert_eq!(
        scenario::cell_text(harness.state(), document_id, CellAddress::default()).as_deref(),
        Some("**ab**")
    );
    scenario::send_event(&mut harness, scenario::key_event(Key::Z, command));
    scenario::wait_until(&mut harness, |app| {
        !app.pending_history_restores.contains_key(&document_id)
    });
    assert_eq!(
        scenario::cell_text(harness.state(), document_id, CellAddress::default()),
        before
    );
}

#[test]
// Without a selection, bold applies to the whole cell and replaces partial bold inside.
fn bold_without_selection_formats_the_whole_cell() {
    let (_directory, mut harness) = typing_harness("abcd");
    // F2 makes the arrow keys move the caret instead of committing.
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::F2, egui::Modifiers::NONE),
    );
    select_back(&mut harness, 2);
    let command = scenario::command_modifiers(&harness.ctx);
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    assert_eq!(harness.state().edit.buffer, "ab**cd**");
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::ArrowRight, egui::Modifiers::NONE),
    );
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    assert_eq!(harness.state().edit.buffer, "**abcd**");
    scenario::send_event(&mut harness, scenario::key_event(Key::B, command));
    assert_eq!(harness.state().edit.buffer, "abcd");
}

#[test]
// A pipe typed in source editing is escaped on save, so the table keeps its columns.
fn source_edit_pipe_is_escaped_on_save() {
    let directory = scenario::ScenarioDirectory::new();
    let path = directory.0.join("pipe.md");
    std::fs::write(&path, "| A | B |\n| --- | --- |\n| x | keep |\n").expect("write a table");
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::queue_open_and_wait(&mut harness, path.clone());
    let document_id = harness.state().workspace.active_document.unwrap();
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .display_mode = crate::document::DocumentDisplayMode::Source;
    harness.step();

    // Type the pipe as Markdown source and commit it.
    scenario::click_cell(&mut harness, "A2");
    scenario::send_event(&mut harness, egui::Event::Text("a|b".to_owned()));
    assert!(harness.state().edit.rich.is_none(), "source editing");
    assert_eq!(harness.state().edit.buffer, "a|b");
    scenario::send_event(
        &mut harness,
        scenario::key_event(Key::Enter, egui::Modifiers::NONE),
    );
    scenario::wait_until(&mut harness, |app| app.pending_structures.is_empty());

    // Save and read the file back as a table.
    let command = scenario::command_modifiers(&harness.ctx);
    scenario::send_event(&mut harness, scenario::key_event(Key::S, command));
    scenario::wait_until(&mut harness, |app| app.pending_saves.is_empty());
    let bytes = std::fs::read(&path).expect("the edit is saved in place");
    assert_eq!(
        std::str::from_utf8(&bytes).expect("saved Markdown is UTF-8"),
        "| A | B |\n| --- | --- |\n| a\\|b | keep |\n"
    );
    let saved = crate::markdown_adapter::MarkdownDocument::parse(bytes).expect("table parses");
    let row = &saved.tables[0].rows[1];
    assert_eq!(row.len(), 2);
    assert_eq!(row[1].value, "keep");
    assert_eq!(
        saved
            .cell_display_text_for_search(0, 1, 0, &row[0].value, crate::i18n::Language::English)
            .expect("plain cell has a display value"),
        "a|b"
    );
}
