use crate::document::{CellAddress, CellInput, EditSession, EditTarget};

// Starts a live-mode edit of one Markdown cell source.
fn rich_session(source: &str) -> EditSession {
    let mut edit = EditSession::default();
    edit.begin(
        1,
        CellAddress { row: 0, column: 0 },
        CellInput::Text(source.to_owned()),
        EditTarget::Cell,
    );
    edit.rich_allowed = true;
    edit.refresh_rich();
    edit
}

// Typing inside bold text keeps it bold and writes the source with markers.
#[test]
fn typing_inside_bold_stays_bold() {
    let mut edit = rich_session("a **bc** d");
    assert_eq!(edit.editor_text(), "a bc d");
    assert!(edit.set_editor_text("a bXc d", (3, 3)));
    assert_eq!(edit.buffer, "a **bXc** d");
}

// A line break typed in the editor is saved as `<br>`.
#[test]
fn line_break_is_saved_as_br() {
    let mut edit = rich_session("ab");
    edit.set_editor_text("a\nb", (1, 1));
    assert_eq!(edit.buffer, "a<br>b");
}

// Bold on a selection is real formatting, and undo removes only the formatting.
#[test]
fn bold_toggle_is_undone_as_one_step() {
    let mut edit = rich_session("hello world");
    let rich = edit.rich.as_mut().expect("plain text uses the styled view");
    rich.toggle(crate::markdown_adapter::RichAttribute::Bold, 0..5, (0, 5));
    edit.write_rich_source(0..5);
    assert_eq!(edit.buffer, "**hello** world");
    let rich = edit.rich.as_mut().expect("still styled");
    assert_eq!(rich.step_history(false, (0, 5)), Some((0, 5)));
    edit.write_rich_source(0..0);
    assert_eq!(edit.buffer, "hello world");
    let rich = edit.rich.as_mut().expect("still styled");
    rich.step_history(true, (0, 5));
    edit.write_rich_source(0..0);
    assert_eq!(edit.buffer, "**hello** world");
}

// Bold over a range that holds partial bold makes the whole range bold, then removes it.
#[test]
fn outer_bold_replaces_partial_bold_inside() {
    let mut edit = rich_session("ab**cd**");
    let rich = edit.rich.as_mut().expect("styled");
    rich.toggle(crate::markdown_adapter::RichAttribute::Bold, 0..4, (0, 0));
    edit.write_rich_source(0..4);
    assert_eq!(edit.buffer, "**abcd**");
    let rich = edit.rich.as_mut().expect("styled");
    rich.toggle(crate::markdown_adapter::RichAttribute::Bold, 0..4, (0, 0));
    edit.write_rich_source(0..4);
    assert_eq!(edit.buffer, "abcd");
}

// Typing and formatting undo in the order they happened.
#[test]
fn typing_and_formatting_undo_in_order() {
    let mut edit = rich_session("");
    edit.set_editor_text("abc", (0, 0));
    let rich = edit.rich.as_mut().expect("styled");
    rich.toggle(crate::markdown_adapter::RichAttribute::Italic, 0..3, (0, 3));
    edit.write_rich_source(0..3);
    assert_eq!(edit.buffer, "*abc*");
    edit.rich
        .as_mut()
        .expect("styled")
        .step_history(false, (0, 3));
    edit.write_rich_source(0..0);
    assert_eq!(edit.buffer, "abc");
    edit.rich
        .as_mut()
        .expect("styled")
        .step_history(false, (3, 3));
    edit.write_rich_source(0..0);
    assert_eq!(edit.buffer, "");
}

// An IME composition and its commit are one undo step.
#[test]
fn ime_composition_is_one_undo_step() {
    let mut edit = rich_session("x");
    edit.composing = true;
    edit.set_editor_text("xに", (1, 1));
    edit.set_editor_text("xにほ", (1, 2));
    edit.composing = false;
    edit.set_editor_text("x日本", (1, 3));
    assert_eq!(edit.buffer, "x日本");
    edit.rich
        .as_mut()
        .expect("styled")
        .step_history(false, (3, 3));
    edit.write_rich_source(0..0);
    assert_eq!(edit.buffer, "x");
}

// A typed formula is written without Markdown escapes and leaves the styled view.
#[test]
fn formula_text_is_written_as_typed() {
    let mut edit = rich_session("");
    edit.set_editor_text("=A1*2_x", (0, 0));
    assert_eq!(edit.buffer, "=A1*2_x");
    assert_eq!(edit.refresh_rich(), crate::document::RichRefresh::Stopped);
    assert!(edit.rich.is_none());
}

// Cells with images keep source editing.
#[test]
fn image_cell_uses_source_editing() {
    let edit = rich_session("![x](a.png)");
    assert!(edit.rich.is_none());
    assert_eq!(edit.editor_text(), "![x](a.png)");
}

// A change made to the source by another command rebuilds the view as one undo step.
#[test]
fn external_source_change_rebuilds_the_view() {
    let mut edit = rich_session("a");
    edit.buffer = "**a**".to_owned();
    assert_eq!(edit.refresh_rich(), crate::document::RichRefresh::Rebuilt);
    assert_eq!(edit.editor_text(), "a");
    assert!(edit.rich.as_ref().expect("styled").text.styles[0].bold);
}
