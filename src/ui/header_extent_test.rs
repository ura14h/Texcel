use super::scenario_tests::{
    ScenarioDirectory, command_modifiers, key_event, queue_open_and_wait, scenario_harness,
    select_cell_by_name_box, send_batch, send_event,
};
use super::*;
use std::fs;
use std::time::Duration;

type AppHarness = egui_kittest::Harness<'static, TexcelApp>;

/// Lets workers finish while the app keeps drawing frames.
fn settle(harness: &mut AppHarness, frames: usize) {
    for _ in 0..frames {
        send_batch(harness, []);
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// Returns the color of the first painted label that reads exactly `label`.
fn label_color(harness: &AppHarness, label: &str) -> Color32 {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => text
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color),
            _ => None,
        })
        .unwrap_or_else(|| panic!("header label {label} is painted"))
}

/// Returns the fill painted last under the label that reads exactly `label`.
fn label_fill(harness: &AppHarness, label: &str) -> Color32 {
    let shapes = &harness.output().shapes;
    let (index, position) = shapes
        .iter()
        .enumerate()
        .find_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some((index, text.pos + text.galley.rect.center().to_vec2()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("header label {label} is painted"));
    shapes[..index]
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.rect.contains(position) && rect.fill != Color32::TRANSPARENT =>
            {
                Some(rect.fill)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("header label {label} has a fill"))
}

#[test]
/// Headers inside the saved range are strong, and follow typing and Undo right away.
fn saved_range_headers_follow_edits_and_undo() {
    let directory = ScenarioDirectory::new();
    let path = directory.0.join("extent.md");
    fs::write(&path, "| x | x |\n| --- | --- |\n| x | x |\n").expect("write the input file");
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    queue_open_and_wait(&mut harness, path);
    settle(&mut harness, 20);
    // Move the selection away from the headers being compared.
    select_cell_by_name_box(&mut harness, "A1");
    settle(&mut harness, 10);

    let strong = label_color(&harness, "B");
    let weak = label_color(&harness, "D");
    assert_ne!(strong, weak, "saved and unsaved column headers differ");
    // Past the saved range the header fill is fainter too, for rows and columns alike.
    let palette = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals);
    assert_eq!(label_fill(&harness, "B"), palette.header_background);
    assert_eq!(label_fill(&harness, "D"), palette.outside_header_background);
    assert_eq!(label_fill(&harness, "2"), palette.header_background);
    assert_eq!(label_fill(&harness, "4"), palette.outside_header_background);
    assert_ne!(palette.header_background, palette.outside_header_background);
    assert_ne!(palette.background, palette.outside_header_background);
    assert_eq!(
        label_color(&harness, "2"),
        strong,
        "saved row header is strong"
    );
    assert_eq!(
        label_color(&harness, "4"),
        weak,
        "row past the saved range is weak"
    );

    // Typing into C4 grows the saved range to C and 4 at once.
    select_cell_by_name_box(&mut harness, "C4");
    send_event(&mut harness, egui::Event::Text("y".to_owned()));
    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));
    settle(&mut harness, 60);
    select_cell_by_name_box(&mut harness, "A1");
    settle(&mut harness, 10);
    assert_eq!(label_color(&harness, "C"), strong);
    assert_eq!(label_color(&harness, "4"), strong);
    assert_eq!(label_color(&harness, "D"), weak);

    // Undo shrinks the saved range back.
    let command = command_modifiers(&harness.ctx);
    send_event(&mut harness, key_event(Key::Z, command));
    settle(&mut harness, 60);
    select_cell_by_name_box(&mut harness, "A1");
    settle(&mut harness, 10);
    assert_eq!(label_color(&harness, "C"), weak);
    assert_eq!(label_color(&harness, "4"), weak);
}

/// Returns the vertical center of the painted label that reads exactly `label`.
fn label_center_y(harness: &AppHarness, label: &str) -> f32 {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.pos.y + text.galley.rect.center().y)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("header label {label} is painted"))
}

#[test]
/// A row header scrolling out at the top keeps its number in the middle of what is shown:
/// scrolled by a third of a row, the number moves up by half of that, not all of it.
fn a_row_number_stays_centered_while_its_row_scrolls_out() {
    let directory = ScenarioDirectory::new();
    let path = directory.0.join("scroll.md");
    fs::write(&path, "| x |\n| --- |\n| x |\n").expect("write the input file");
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    queue_open_and_wait(&mut harness, path);
    settle(&mut harness, 20);
    select_cell_by_name_box(&mut harness, "A5");
    settle(&mut harness, 10);
    let before = label_center_y(&harness, "1");
    let document_id = harness.state().workspace.active_document().unwrap().id;
    let table_id = harness.state().workspace.documents[&document_id].active_table;
    let shift = 10.0;
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .view_mut(table_id)
        .unwrap()
        .scroll
        .y = shift;
    settle(&mut harness, 10);
    let after = label_center_y(&harness, "1");
    assert!(
        (before - after - shift / 2.0).abs() < 1.0,
        "the number moved from {before} to {after}"
    );
}

#[test]
/// Ctrl+wheel (Cmd+wheel on macOS) over the sheet zooms it 10% per notch, like the zoom
/// keys: halves of a notch from a fine wheel add up, and the row under the pointer stays
/// where it was.
fn wheel_with_the_command_key_zooms_ten_percent_a_notch_around_the_pointer() {
    let directory = ScenarioDirectory::new();
    let path = directory.0.join("zoom.md");
    fs::write(&path, "| x |\n| --- |\n| x |\n").expect("write the input file");
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    queue_open_and_wait(&mut harness, path);
    settle(&mut harness, 20);
    let before = label_center_y(&harness, "10");
    let pointer = egui::Pos2::new(300.0, before);
    let command = command_modifiers(&harness.ctx);
    let notch = |lines: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::Vec2::new(0.0, lines),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: command,
    };
    send_batch(
        &mut harness,
        [egui::Event::PointerMoved(pointer), notch(1.0)],
    );
    settle(&mut harness, 20);
    assert_eq!(harness.state().sheet_zoom.0, 1.1, "one notch zooms in 10%");
    send_batch(&mut harness, [notch(0.5)]);
    settle(&mut harness, 5);
    assert_eq!(harness.state().sheet_zoom.0, 1.1, "half a notch waits");
    send_batch(&mut harness, [notch(0.5)]);
    settle(&mut harness, 20);
    let zoom = harness.state().sheet_zoom.0;
    assert_eq!(zoom, 1.2, "two halves make one notch");
    // Row heights are whole pixels at each zoom, so the row may shift by a few pixels,
    // but it stays under the pointer.
    let after = label_center_y(&harness, "10");
    let row_height = label_center_y(&harness, "11") - after;
    assert!(
        (after - before).abs() < row_height / 2.0,
        "row 10 stayed under the pointer: {before} then {after}"
    );
    // The wheel without the key scrolls instead and leaves the zoom alone.
    send_batch(
        &mut harness,
        [egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::Vec2::new(0.0, -40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    settle(&mut harness, 20);
    assert_eq!(harness.state().sheet_zoom.0, zoom);
}
