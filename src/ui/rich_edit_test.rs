use super::*;
use egui_kittest::Harness;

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

#[test]
// The formula bar editor grows when its lines no longer fit in one bar height.
fn formula_bar_grows_for_line_breaks() {
    let (_directory, mut harness) = typing_harness("ab");
    harness
        .state_mut()
        .edit
        .switch_target(crate::document::EditTarget::FormulaBar);
    harness.state_mut().request_editor_focus = true;
    harness.step();
    harness.step();
    let one_line = editor_height(&harness);
    for _ in 0..2 {
        scenario::send_event(
            &mut harness,
            scenario::key_event(Key::Enter, egui::Modifiers::ALT),
        );
    }
    assert_eq!(harness.state().edit.editor_text(), "ab\n\n");
    assert!(editor_height(&harness) > one_line);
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
