use super::*;
use crate::ui::scenario_tests as scenario;
use egui_kittest::{
    Harness,
    kittest::{By, Queryable},
};
use std::time::{Duration, Instant};

const B2: CellAddress = CellAddress { row: 1, column: 1 };
const D3: CellAddress = CellAddress { row: 2, column: 3 };
const A5: CellAddress = CellAddress { row: 4, column: 0 };

/// A Markdown table with "needle" in B2, D3 ("a needle"), and A5, opened through the normal
/// loader, with A1 selected.
fn find_harness() -> (
    Harness<'static, TexcelApp>,
    DocumentId,
    TableId,
    scenario::ScenarioDirectory,
) {
    let directory = scenario::ScenarioDirectory::new();
    let path = directory.0.join("find.md");
    std::fs::write(
        &path,
        "| h1 | h2 | h3 | h4 |\n| --- | --- | --- | --- |\n\
         | x | needle | x | x |\n| x | x | x | a needle |\n| x | x | x | x |\n\
         | needle | x | x | x |\n",
    )
    .expect("write the fixture");
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::queue_open_and_wait(&mut harness, path);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table)
    };
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .view_mut(table_id)
        .unwrap()
        .set_selection(CellRange::single(CellAddress::default()));
    harness.step();
    (harness, document_id, table_id, directory)
}

/// Opens a search window for "needle" and lets it take the keyboard.
fn open_search(harness: &mut Harness<'_, TexcelApp>, kind: SearchDialogKind) {
    harness.state_mut().start_search_dialog(kind);
    let dialog = harness.state_mut().search_dialog.as_mut().unwrap();
    dialog.query = "needle".to_owned();
    dialog.replacement = "pin".to_owned();
    harness.step();
    harness.step();
}

/// Sends one key with modifiers through a normal frame.
fn press(harness: &mut Harness<'_, TexcelApp>, key: Key, modifiers: egui::Modifiers) {
    harness.event(egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    });
    harness.step();
}

/// Steps until the document's search finished.
fn wait_for_search(harness: &mut Harness<'_, TexcelApp>, document_id: DocumentId) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while harness.state().pending_searches.contains_key(&document_id) {
        assert!(Instant::now() < deadline, "the search finishes");
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.step();
}

/// Returns the table's selection and active cell.
fn selection(
    harness: &Harness<'_, TexcelApp>,
    document_id: DocumentId,
    table_id: TableId,
) -> (CellRange, CellAddress) {
    let view = harness.state().workspace.documents[&document_id]
        .view(table_id)
        .unwrap();
    (view.selection, view.active_cell())
}

/// Returns one cell's text.
fn cell_text(
    harness: &Harness<'_, TexcelApp>,
    document_id: DocumentId,
    address: CellAddress,
) -> String {
    harness.state().workspace.documents[&document_id].tables[0]
        .cell(address)
        .map(|cell| cell.input.source_text())
        .unwrap_or_default()
}

#[test]
// Enter moves to the next match after the active cell and Shift+Enter to the previous one,
// wrapping round. One search serves every step until the document changes.
fn enter_moves_between_matches_in_order_and_wraps() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Find);
    press(&mut harness, Key::Enter, egui::Modifiers::NONE);
    wait_for_search(&mut harness, document_id);
    assert_eq!(selection(&harness, document_id, table_id).1, B2);

    for expected in [D3, A5, B2] {
        press(&mut harness, Key::Enter, egui::Modifiers::NONE);
        assert!(
            harness.state().pending_searches.is_empty(),
            "the results are reused"
        );
        assert_eq!(selection(&harness, document_id, table_id).1, expected);
    }
    press(&mut harness, Key::Enter, egui::Modifiers::SHIFT);
    assert_eq!(selection(&harness, document_id, table_id).1, A5);
    assert!(
        harness.state().search_dialog.is_some(),
        "the window stays open"
    );
}

#[test]
// Find All lists every match as Table!cell with its text; clicking a row moves there.
fn find_all_lists_the_matches_and_a_row_moves_there() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Find);
    harness.state_mut().run_search_step(SearchStep::List);
    wait_for_search(&mut harness, document_id);
    harness.step();
    let row = harness
        .query_all(By::new().label_contains("!D3"))
        .next()
        .expect("the list shows D3")
        .rect();
    assert!(
        harness
            .query_all(By::new().label_contains("!D3  a needle"))
            .next()
            .is_some(),
        "the row shows the cell's text after its name"
    );
    scenario::click_point(&mut harness, row.center());
    harness.step();
    assert_eq!(selection(&harness, document_id, table_id).1, D3);
}

#[test]
// The window is modeless: a click on the sheet selects there while the window stays open.
fn the_sheet_stays_usable_while_the_window_is_open() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Find);
    assert!(!harness.state().modal_input_blocked());
    scenario::click_cell(&mut harness, "C4");
    assert_eq!(
        selection(&harness, document_id, table_id).1,
        CellAddress { row: 3, column: 2 }
    );
    assert!(harness.state().search_dialog.is_some());
}

#[test]
// With several cells selected the search covers them, and moving between matches moves only
// the active cell, so the selection and the results stay as they were.
fn selection_scope_moves_only_the_active_cell() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    let range = CellRange {
        anchor: CellAddress::default(),
        head: CellAddress { row: 4, column: 3 },
    };
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .view_mut(table_id)
        .unwrap()
        .set_selection(range);
    open_search(&mut harness, SearchDialogKind::Find);
    assert_eq!(
        harness.state().search_dialog.as_ref().unwrap().scope,
        SearchScope::Selection
    );
    press(&mut harness, Key::Enter, egui::Modifiers::NONE);
    wait_for_search(&mut harness, document_id);
    assert_eq!(selection(&harness, document_id, table_id), (range, B2));
    press(&mut harness, Key::Enter, egui::Modifiers::NONE);
    assert!(harness.state().pending_searches.is_empty());
    assert_eq!(selection(&harness, document_id, table_id), (range, D3));
}

#[test]
// Replace moves to a match first; on a match it replaces that cell alone, moves on, and can
// be undone.
fn replace_changes_the_active_match_then_moves_on() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Replace);
    harness.state_mut().run_search_step(SearchStep::ReplaceOne);
    wait_for_search(&mut harness, document_id);
    assert_eq!(selection(&harness, document_id, table_id).1, B2);
    assert_eq!(cell_text(&harness, document_id, B2), "needle");

    harness.state_mut().run_search_step(SearchStep::ReplaceOne);
    wait_for_search(&mut harness, document_id);
    wait_for_search(&mut harness, document_id);
    assert_eq!(cell_text(&harness, document_id, B2), "pin");
    assert_eq!(cell_text(&harness, document_id, D3), "a needle");
    assert_eq!(selection(&harness, document_id, table_id).1, D3);

    harness.state_mut().apply_undo(false);
    harness.step();
    assert_eq!(cell_text(&harness, document_id, B2), "needle");
}

#[test]
// Replace All shows the changes and replaces nothing until they are applied.
fn replace_all_shows_the_changes_then_applies_them() {
    let (mut harness, document_id, _, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Replace);
    harness.state_mut().run_search_step(SearchStep::ReplaceAll);
    wait_for_search(&mut harness, document_id);
    assert!(
        harness
            .state()
            .search_dialog
            .as_ref()
            .unwrap()
            .replace_preview
            .is_some()
    );
    assert_eq!(cell_text(&harness, document_id, D3), "a needle");
    assert!(
        harness
            .query_all(By::new().label_contains("!D3  a needle  →  a pin"))
            .next()
            .is_some(),
        "the preview shows each change"
    );

    let apply = crate::i18n::context_text(&harness.ctx, "dialog-replace-apply");
    let button = harness
        .query_all(By::new().role(egui::Role::Button).label(&apply))
        .next()
        .expect("the apply button is shown")
        .rect();
    scenario::click_point(&mut harness, button.center());
    harness.step();
    for (address, expected) in [(B2, "pin"), (D3, "a pin"), (A5, "pin")] {
        assert_eq!(cell_text(&harness, document_id, address), expected);
    }
}

#[test]
// Replace pressed first, before any search, on a cell that matches replaces that cell and moves
// on; without results it searches first, then decides on the active cell like it does later.
fn replace_on_a_matching_cell_replaces_it_even_before_a_search() {
    let (mut harness, document_id, table_id, _directory) = find_harness();
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .view_mut(table_id)
        .unwrap()
        .set_selection(CellRange::single(B2));
    open_search(&mut harness, SearchDialogKind::Replace);
    assert!(
        harness
            .state()
            .search_dialog
            .as_ref()
            .unwrap()
            .results
            .is_none()
    );
    harness.state_mut().run_search_step(SearchStep::ReplaceOne);
    wait_for_search(&mut harness, document_id);
    assert_eq!(cell_text(&harness, document_id, B2), "pin");
    assert_eq!(cell_text(&harness, document_id, D3), "a needle");
    assert_eq!(selection(&harness, document_id, table_id).1, D3);
}

#[test]
// The Replace All list spans the window whatever its rows hold, so its scroll bar stays at the
// window's right edge instead of following the width of the rows on screen.
fn replace_all_list_spans_the_window_with_short_rows() {
    let (mut harness, document_id, _, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Replace);
    harness.state_mut().run_search_step(SearchStep::ReplaceAll);
    wait_for_search(&mut harness, document_id);
    harness.step();
    // The search window sits at the right; the name box and formula bar are at the top left.
    let field_right = harness
        .query_all(By::new().role(egui::Role::TextInput))
        .map(|node| node.rect())
        .filter(|rect| rect.left() > 400.0)
        .map(|rect| rect.right())
        .fold(f32::MIN, f32::max);
    let row = harness
        .query_all(By::new().label_contains("!B2  needle  →  pin"))
        .next()
        .expect("the change list shows B2")
        .rect();
    assert!(
        (row.right() - field_right).abs() <= 1.0,
        "the row ({row:?}) reaches the window's right edge ({field_right})"
    );
}

#[test]
// With many changes in a short window, the Replace All buttons stay on screen: the list takes
// only the height left in the search window, which is never taller than its window.
fn replace_all_buttons_stay_on_screen_in_a_short_window() {
    let directory = scenario::ScenarioDirectory::new();
    let path = directory.0.join("many.md");
    let mut text = String::from("| h1 |\n| --- |\n");
    for row in 0..40 {
        text.push_str(&format!("| needle {row} |\n"));
    }
    std::fs::write(&path, text).expect("write the fixture");
    let settings = directory.0.join("settings.json");
    let mut harness = Harness::builder()
        .with_size([900.0, 420.0])
        .build_eframe(move |creation| TexcelApp::new_with_settings_path(creation, Some(settings)));
    scenario::wait_until(&mut harness, |app| app.settings_loaded);
    scenario::queue_open_and_wait(&mut harness, path);
    let document_id = harness.state().workspace.active_document().unwrap().id;
    open_search(&mut harness, SearchDialogKind::Replace);
    harness.state_mut().run_search_step(SearchStep::ReplaceAll);
    wait_for_search(&mut harness, document_id);
    harness.step();
    harness.step();
    let screen = harness.ctx.content_rect();
    for key in ["dialog-replace-apply", "action-cancel"] {
        let label = crate::i18n::context_text(&harness.ctx, key);
        let button = harness
            .query_all(By::new().role(egui::Role::Button).label(&label))
            .next()
            .unwrap_or_else(|| panic!("{label} is shown"))
            .rect();
        assert!(
            screen.contains_rect(button),
            "{label} ({button:?}) lies on the screen ({screen:?})"
        );
    }
}

#[test]
// The step buttons follow the platform's button rule: right-aligned, with the default action
// (Find Next) at the right end on macOS and at the left of the row elsewhere.
fn find_buttons_follow_the_platform_order() {
    let (mut harness, _, _, _directory) = find_harness();
    open_search(&mut harness, SearchDialogKind::Find);
    let rect = |harness: &Harness<'_, TexcelApp>, key: &str| {
        let label = crate::i18n::context_text(&harness.ctx, key);
        harness
            .query_all(By::new().role(egui::Role::Button).label(&label))
            .next()
            .unwrap_or_else(|| panic!("{label} is shown"))
            .rect()
    };
    let next = rect(&harness, "dialog-find-next");
    let previous = rect(&harness, "dialog-find-previous");
    let all = rect(&harness, "dialog-find-all");
    if cfg!(target_os = "macos") {
        assert!(all.left() < previous.left() && previous.left() < next.left());
    } else {
        assert!(next.left() < previous.left() && previous.left() < all.left());
    }
    // Right-aligned: the row ends where the search field ends.
    let field_right = harness
        .query_all(By::new().role(egui::Role::TextInput))
        .map(|node| node.rect())
        .filter(|field| field.left() > 400.0)
        .map(|field| field.right())
        .fold(f32::MIN, f32::max);
    let row_right = next.right().max(all.right());
    assert!(
        (row_right - field_right).abs() <= 1.0,
        "the buttons end at the window's right edge: {row_right} vs {field_right}"
    );
}

/// Opens the Replace window over a table of 40 matches and prepares Replace All.
fn replace_all_preview_harness(
    height: f32,
) -> (Harness<'static, TexcelApp>, scenario::ScenarioDirectory) {
    let directory = scenario::ScenarioDirectory::new();
    let path = directory.0.join("many.md");
    let mut text = String::from("| h1 |\n| --- |\n");
    for row in 0..40 {
        text.push_str(&format!("| needle {row} |\n"));
    }
    std::fs::write(&path, text).expect("write the fixture");
    let settings = directory.0.join("settings.json");
    let mut harness = Harness::builder()
        .with_size([900.0, height])
        .build_eframe(move |creation| TexcelApp::new_with_settings_path(creation, Some(settings)));
    scenario::wait_until(&mut harness, |app| app.settings_loaded);
    scenario::queue_open_and_wait(&mut harness, path);
    let document_id = harness.state().workspace.active_document().unwrap().id;
    open_search(&mut harness, SearchDialogKind::Replace);
    harness.state_mut().run_search_step(SearchStep::ReplaceAll);
    wait_for_search(&mut harness, document_id);
    harness.step();
    harness.step();
    (harness, directory)
}

/// Returns where the button with the translated label is drawn.
fn button_rect(harness: &Harness<'_, TexcelApp>, key: &str) -> Rect {
    let label = crate::i18n::context_text(&harness.ctx, key);
    harness
        .query_all(By::new().role(egui::Role::Button).label(&label))
        .next()
        .unwrap_or_else(|| panic!("{label} is shown"))
        .rect()
}

#[test]
// The Replace All buttons come after the list of changes, like other dialogs' buttons.
fn replace_all_buttons_sit_below_the_list() {
    let (harness, _directory) = replace_all_preview_harness(620.0);
    let first_row = harness
        .query_all(By::new().label_contains("!A2  needle 0"))
        .next()
        .expect("the list shows the first change")
        .rect();
    let apply = button_rect(&harness, "dialog-replace-apply");
    assert!(
        apply.top() > first_row.bottom(),
        "the buttons ({apply:?}) are below the list ({first_row:?})"
    );
}

#[test]
// While it shows a list, the window can be made taller by dragging its lower edge: the list
// takes the added height and the buttons stay below it.
fn dragging_the_lower_edge_makes_the_list_taller() {
    let (mut harness, _directory) = replace_all_preview_harness(760.0);
    let before = button_rect(&harness, "dialog-replace-apply");
    let window = replace_window(&harness);
    let edge = egui::pos2(window.center().x, window.bottom() - 1.0);
    let to = edge + egui::vec2(0.0, 80.0);
    scenario::send_batch(&mut harness, [egui::Event::PointerMoved(edge)]);
    scenario::send_batch(
        &mut harness,
        [egui::Event::PointerButton {
            pos: edge,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    scenario::send_batch(&mut harness, [egui::Event::PointerMoved(to)]);
    scenario::send_batch(
        &mut harness,
        [egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    harness.step();
    harness.step();
    let after = button_rect(&harness, "dialog-replace-apply");
    assert!(
        after.top() > before.top() + 40.0,
        "the buttons moved down with the edge: {before:?} -> {after:?}"
    );
    let heights = hover_list_heights(&mut harness);
    assert!(
        heights.iter().all(|height| *height == heights[0]),
        "the dragged height holds while the pointer moves over the list: {heights:?}"
    );
}

/// Returns where the Replace window is drawn.
fn replace_window(harness: &Harness<'_, TexcelApp>) -> Rect {
    harness
        .query_all(By::new().role(egui::Role::Window))
        .map(|node| node.rect())
        .find(|rect| rect.left() > 300.0)
        .expect("the Replace window is shown")
}

/// Moves the pointer over the change list for several frames and returns the window's
/// height after each.
fn hover_list_heights(harness: &mut Harness<'_, TexcelApp>) -> Vec<f32> {
    let row = harness
        .query_all(By::new().label_contains("!A3  needle 1"))
        .next()
        .expect("the list shows the second change")
        .rect();
    (0..20)
        .map(|step| {
            let point = row.center() + egui::vec2(0.0, (step % 5) as f32 * 7.0);
            scenario::send_batch(harness, [egui::Event::PointerMoved(point)]);
            replace_window(harness).height()
        })
        .collect()
}

#[test]
// Moving the pointer over the change list repaints the window every frame; its height stays
// what it was, because the list takes only the room left above the buttons.
fn hovering_the_change_list_keeps_the_window_height() {
    let (mut harness, _directory) = replace_all_preview_harness(760.0);
    let before = replace_window(&harness).height();
    let heights = hover_list_heights(&mut harness);
    assert!(
        heights.iter().all(|height| *height == before),
        "the window keeps its height ({before}): {heights:?}"
    );
}

#[test]
// The Replace window keeps the same inset as the other dialogs: its buttons end the shared
// dialog margin inside the window's outline, on the right and at the bottom.
fn replace_window_uses_the_dialog_margin() {
    let (harness, _directory) = replace_all_preview_harness(760.0);
    let window = replace_window(&harness);
    let apply = button_rect(&harness, "dialog-replace-apply");
    let cancel = button_rect(&harness, "action-cancel");
    let stroke = harness.ctx.global_style().visuals.window_stroke.width;
    let inset = visual::DIALOG_MARGIN + stroke;
    let right = apply.right().max(cancel.right());
    assert!(
        (window.right() - right - inset).abs() <= 1.0,
        "right inset {} in {window:?}",
        window.right() - right
    );
    assert!(
        (window.bottom() - apply.bottom() - inset).abs() <= 1.0,
        "bottom inset {} in {window:?}",
        window.bottom() - apply.bottom()
    );
}
