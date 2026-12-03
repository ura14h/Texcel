use super::scenario_tests::{
    ScenarioDirectory, cell_text, click_cell, key_event, scenario_harness, select_cell_by_name_box,
    send_batch, send_event, wait_until,
};
use super::*;
use egui_kittest::kittest::{By, Queryable};

/// Finds the on-screen rectangle of one grid cell by its address label.
fn cell_rect(harness: &egui_kittest::Harness<'_, TexcelApp>, label: &str) -> Rect {
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains(label))
        .next()
        .unwrap_or_else(|| panic!("{label} is visible"))
        .rect()
}

/// Types 1 and 2 into A1:A2, selects them, and presses the fill handle without releasing it.
/// Returns the press point and the center of A4.
fn press_fill_handle_of_a1_a2(harness: &mut egui_kittest::Harness<'_, TexcelApp>) -> (Pos2, Pos2) {
    press_fill_handle_of_a1_a2_at(harness, ["1", "2"], -Vec2::splat(3.0))
}

/// Like `press_fill_handle_of_a1_a2` with `values` in A1:A2, pressing at `offset` from A2's
/// bottom-right corner.
fn press_fill_handle_of_a1_a2_at(
    harness: &mut egui_kittest::Harness<'_, TexcelApp>,
    values: [&str; 2],
    offset: Vec2,
) -> (Pos2, Pos2) {
    click_cell(harness, "A1");
    for value in values {
        send_batch(harness, [egui::Event::Text(value.to_owned())]);
        send_event(harness, key_event(Key::Enter, egui::Modifiers::NONE));
    }
    select_cell_by_name_box(harness, "A1:A2");
    let start = cell_rect(harness, "A2").right_bottom() + offset;
    let end = cell_rect(harness, "A4").center();
    send_batch(harness, [egui::Event::PointerMoved(start)]);
    send_batch(
        harness,
        [egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    (start, end)
}

/// Moves the pressed pointer toward the end point over several frames.
fn drag_pointer(harness: &mut egui_kittest::Harness<'_, TexcelApp>, start: Pos2, end: Pos2) {
    for step in 1..=4 {
        let point = start + (end - start) * (step as f32 / 4.0);
        send_batch(harness, [egui::Event::PointerMoved(point)]);
    }
}

/// Collects the horizontal selection frame bands painted in the latest frame, as their
/// left and right ends along the band's center line.
fn horizontal_selection_lines(harness: &egui_kittest::Harness<'_, TexcelApp>) -> Vec<[Pos2; 2]> {
    // Walks nested shape lists so outlines inside grouped shapes are found too.
    fn collect(shape: &egui::epaint::Shape, color: Color32, lines: &mut Vec<[Pos2; 2]>) {
        match shape {
            egui::epaint::Shape::Rect(band)
                if band.fill == color && band.rect.width() > band.rect.height() =>
            {
                let y = band.rect.center().y;
                lines.push([
                    Pos2::new(band.rect.left(), y),
                    Pos2::new(band.rect.right(), y),
                ]);
            }
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, color, lines);
                }
            }
            _ => {}
        }
    }
    let color = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals).selection;
    let mut lines = Vec::new();
    for clipped in &harness.output().shapes {
        collect(&clipped.shape, color, &mut lines);
    }
    lines
}

/// Reports whether a horizontal frame band runs along the bottom edge of the cell rectangle.
fn has_bottom_outline(lines: &[[Pos2; 2]], cell: Rect) -> bool {
    lines.iter().any(|[from, to]| {
        (from.y - cell.bottom()).abs() < 1.0
            && from.x.min(to.x) <= cell.center().x
            && from.x.max(to.x) >= cell.center().x
    })
}

#[test]
/// Outlines the range the fill handle would fill while the drag is still in progress.
fn dragging_the_fill_handle_outlines_the_target_before_release() {
    let directory = ScenarioDirectory::new();
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    let (start, end) = press_fill_handle_of_a1_a2(&mut harness);
    let source_bottom = cell_rect(&harness, "A2");
    let target_bottom = cell_rect(&harness, "A4");
    drag_pointer(&mut harness, start, end);

    let lines = horizontal_selection_lines(&harness);
    assert!(has_bottom_outline(&lines, target_bottom));
    assert!(!has_bottom_outline(&lines, source_bottom));
    let document_id = harness.state().workspace.active_document.unwrap();
    assert_eq!(
        cell_text(
            harness.state(),
            document_id,
            CellAddress { row: 3, column: 0 }
        ),
        None
    );
}

#[test]
/// Counts the cells the fill handle would fill in the status line before release.
fn dragging_the_fill_handle_updates_the_selected_cell_count() {
    let directory = ScenarioDirectory::new();
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    harness.state_mut().language = Language::English;
    crate::i18n::set_context_language(&harness.ctx, Language::English);
    let (start, end) = press_fill_handle_of_a1_a2(&mut harness);
    drag_pointer(&mut harness, start, end);
    assert!(
        harness
            .query_all(By::new().label_contains("4 cells selected"))
            .next()
            .is_some(),
        "the status line counts A1:A4 while the button is still down"
    );
}

#[test]
/// Drags the fill handle of 1 and 2 down two rows and gets the next numbers.
fn dragging_the_fill_handle_continues_a_number_sequence() {
    let directory = ScenarioDirectory::new();
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    let (start, end) = press_fill_handle_of_a1_a2(&mut harness);
    drag_pointer(&mut harness, start, end);
    send_batch(
        &mut harness,
        [egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let document_id = harness.state().workspace.active_document.unwrap();
    wait_until(&mut harness, |app| {
        cell_text(app, document_id, CellAddress { row: 3, column: 0 }).is_some()
    });
    let values = (0..4)
        .map(|row| cell_text(harness.state(), document_id, CellAddress { row, column: 0 }))
        .collect::<Vec<_>>();
    assert_eq!(
        values,
        ["1", "2", "3", "4"].map(|value| Some(value.to_owned()))
    );
}

#[test]
/// The handle is centered on the frame's corner, as in Excel, so its half over B3 still
/// starts a fill instead of selecting B3.
fn the_fill_handle_part_over_the_next_cell_starts_a_fill() {
    let directory = ScenarioDirectory::new();
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    let (start, end) = press_fill_handle_of_a1_a2_at(&mut harness, ["1", "2"], Vec2::splat(3.0));
    drag_pointer(&mut harness, start, end);
    send_batch(
        &mut harness,
        [egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let document_id = harness.state().workspace.active_document.unwrap();
    wait_until(&mut harness, |app| {
        cell_text(app, document_id, CellAddress { row: 3, column: 0 }).is_some()
    });
    assert_eq!(
        cell_text(
            harness.state(),
            document_id,
            CellAddress { row: 3, column: 0 }
        ),
        Some("4".to_owned())
    );
}

/// True when the latest frame paints a text that reads exactly `label`.
fn paints_text(harness: &egui_kittest::Harness<'_, TexcelApp>, label: &str) -> bool {
    harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.job.text == label)
    })
}

#[test]
/// While the handle is dragged the cells it would fill show the values it would write, so a
/// fill is told apart from a selection; Esc ends the drag, and its preview, without filling.
fn dragging_the_fill_handle_previews_values_and_esc_cancels_it() {
    let directory = ScenarioDirectory::new();
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    let (start, end) =
        press_fill_handle_of_a1_a2_at(&mut harness, ["100", "200"], -Vec2::splat(3.0));
    drag_pointer(&mut harness, start, end);
    let document_id = harness.state().workspace.active_document.unwrap();
    let revision = harness.state().workspace.documents[&document_id].revision;
    assert!(paints_text(&harness, "300") && paints_text(&harness, "400"));
    assert_eq!(
        cell_text(
            harness.state(),
            document_id,
            CellAddress { row: 2, column: 0 }
        ),
        None,
        "the preview does not write the cell"
    );

    send_event(&mut harness, key_event(Key::Escape, egui::Modifiers::NONE));
    assert!(harness.state().fill_handle_drag.is_none());
    assert!(!paints_text(&harness, "300") && !paints_text(&harness, "400"));
    send_batch(
        &mut harness,
        [egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    send_batch(&mut harness, []);
    assert!(harness.state().pending_structures.is_empty());
    assert_eq!(
        harness.state().workspace.documents[&document_id].revision,
        revision,
        "releasing after Esc fills nothing"
    );
    assert_eq!(
        cell_text(
            harness.state(),
            document_id,
            CellAddress { row: 2, column: 0 }
        ),
        None
    );
}
