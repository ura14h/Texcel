use super::*;
use crate::ui::scenario_tests as scenario;

/// Opens a CSV whose B2 holds two lines and selects that cell.
fn two_line_cell_harness() -> (
    egui_kittest::Harness<'static, TexcelApp>,
    scenario::ScenarioDirectory,
) {
    let directory = scenario::ScenarioDirectory::new();
    let source = directory.0.join("two-lines.csv");
    std::fs::write(&source, "id,note\n1,\"line 1\nline 2\"\n").expect("write the fixture");
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::queue_open_and_wait(&mut harness, source);
    scenario::click_cell(&mut harness, "B2");
    harness.step();
    (harness, directory)
}

/// Returns the painted text runs whose text contains `needle`.
fn painted_galleys(output: &egui::FullOutput, needle: &str) -> Vec<std::sync::Arc<egui::Galley>> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) if text.galley.job.text.contains(needle) => {
                Some(std::sync::Arc::clone(&text.galley))
            }
            _ => None,
        })
        .collect()
}

#[test]
// The formula bar is one line, so a value with a line break shows it as a marker, as the bar's
// editor does, instead of a second line cut off by the bar.
fn formula_bar_shows_a_multi_line_value_on_one_line() {
    let (harness, _directory) = two_line_cell_harness();
    let galleys = painted_galleys(harness.output(), "line 1↲line 2");
    assert!(
        galleys.iter().any(|galley| galley.rows.len() == 1),
        "the bar draws the value on one line with a line-break marker"
    );
}

#[test]
// A click in the bar puts the caret where the marked one-line text was drawn: right of the
// text is the end of the value, after its second line.
fn formula_bar_click_after_a_multi_line_value_puts_the_caret_at_its_end() {
    let (mut harness, _directory) = two_line_cell_harness();
    let preview = harness
        .ctx
        .interactive_rects_last_pass()
        .into_iter()
        .find(|rect| rect.width() > 300.0 && (rect.height() - CHROME_CONTROL_HEIGHT).abs() < 1.0)
        .expect("the formula bar has a wide click area");
    scenario::click_point(
        &mut harness,
        Pos2::new(preview.right() - 20.0, preview.center().y),
    );
    harness.step();
    assert_eq!(
        harness.state().edit.target,
        Some(crate::document::EditTarget::FormulaBar)
    );
    scenario::send_event(&mut harness, egui::Event::Text("X".to_owned()));
    assert_eq!(harness.state().edit.buffer, "line 1\nline 2X");
}
