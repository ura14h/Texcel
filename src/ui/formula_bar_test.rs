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
    // The line-break mark has no glyph: an unseen `n` keeps its place and it is drawn as lines.
    let galleys = painted_galleys(harness.output(), "line 1nline 2");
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

#[test]
// Live editing shows the cell's formatting in the formula bar too, without Markdown marks.
fn formula_bar_preview_draws_live_formatting() {
    let directory = scenario::ScenarioDirectory::new();
    let source = directory.0.join("styled.md");
    std::fs::write(&source, "| A |\n| --- |\n| **bold** plain |\n").expect("write the fixture");
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    scenario::queue_open_and_wait(&mut harness, source);
    scenario::click_cell(&mut harness, "A2");
    harness.step();
    let bar_bold = grid_font_family(true);
    let galleys = painted_galleys(harness.output(), "bold plain");
    assert!(
        galleys.iter().any(|galley| {
            galley.job.sections.iter().any(|section| {
                section.format.font_id.family == bar_bold
                    && &galley.job.text[section.byte_range.start.0..section.byte_range.end.0]
                        == "bold"
            })
        }),
        "the bar draws the bold word in the bold sheet font"
    );
    assert!(painted_galleys(harness.output(), "**bold**").is_empty());
}

#[test]
// The one-line bar shows each line break as `↲`, and in Markdown source each `<br>` tag; both
// are marks rather than content and are drawn faint.
fn formula_bar_preview_marks_line_breaks_faint() {
    let preview = super::FormulaBarPreview::new("a\nb", None, false, FontId::default());
    assert_eq!(preview.shown, "a↲b");
    let faint = |preview: &super::FormulaBarPreview| {
        preview
            .faint
            .iter()
            .map(|range| preview.shown[range.clone()].to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(faint(&preview), ["↲"]);
    let source = super::FormulaBarPreview::new("a<br>b", None, true, FontId::default());
    assert_eq!(faint(&source), ["<br>"]);
    // CSV and formulas are not Markdown source, so the same characters are content.
    let plain = super::FormulaBarPreview::new("a<br>b", None, false, FontId::default());
    assert!(plain.faint.is_empty());
}

#[test]
// When more lines than the bar shows are typed, its scroll bar appears inside the frame, and
// the frame's outline is drawn over it instead of being covered on the right side.
fn formula_bar_scroll_bar_stays_inside_the_frame() {
    let (mut harness, _directory) = two_line_cell_harness();
    let bar = harness
        .ctx
        .interactive_rects_last_pass()
        .into_iter()
        .find(|rect| rect.width() > 300.0 && (rect.height() - CHROME_CONTROL_HEIGHT).abs() < 1.0)
        .expect("the formula bar has a wide click area");
    scenario::click_point(&mut harness, Pos2::new(bar.right() - 20.0, bar.center().y));
    for line in 3..10 {
        scenario::send_event(
            &mut harness,
            scenario::key_event(egui::Key::Enter, egui::Modifiers::ALT),
        );
        scenario::send_event(&mut harness, egui::Event::Text(format!("line {line}")));
    }
    harness.step();
    let selection = harness.ctx.global_style().visuals.selection.stroke.color;
    let shapes = &harness.output().shapes;
    let (outline_index, frame) = shapes
        .iter()
        .enumerate()
        .find_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.stroke.color == selection && rect.rect.height() > CHROME_CONTROL_HEIGHT =>
            {
                Some((index, rect.rect))
            }
            _ => None,
        })
        .expect("the grown editor has a focused outline");
    // The scroll bar's track and handle: narrow filled shapes along the frame's right side.
    let bar_parts = shapes
        .iter()
        .enumerate()
        .filter_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.fill != egui::Color32::TRANSPARENT
                    && rect.rect.width() < 16.0
                    && rect.rect.right() > frame.right() - 20.0
                    && rect.rect.top() >= frame.top() - 1.0
                    && rect.rect.bottom() <= frame.bottom() + 1.0 =>
            {
                Some((index, rect.rect))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(!bar_parts.is_empty(), "the bar shows a scroll bar");
    for (index, part) in bar_parts {
        assert!(
            part.right() <= frame.right() - 2.0,
            "{part:?} inside {frame:?}"
        );
        assert!(
            index < outline_index,
            "the outline is drawn after the scroll bar"
        );
    }
}

#[test]
// A large sheet text size makes the bar's row taller so its text fits; the sheet zoom does not
// change the bar.
fn formula_bar_grows_for_a_large_sheet_text_size() {
    let (mut harness, _directory) = two_line_cell_harness();
    let bar_height = |harness: &egui_kittest::Harness<'_, TexcelApp>| {
        harness
            .ctx
            .interactive_rects_last_pass()
            .into_iter()
            .filter(|rect| rect.width() > 300.0 && rect.top() < 60.0)
            .map(|rect| rect.height())
            .fold(0.0, f32::max)
    };
    assert_eq!(bar_height(&harness), CHROME_CONTROL_HEIGHT);
    harness.state_mut().sheet_zoom = crate::ui::grid_scale::SheetZoom(2.0);
    harness.step();
    assert_eq!(
        bar_height(&harness),
        CHROME_CONTROL_HEIGHT,
        "zoom leaves the bar alone"
    );
    let ctx = harness.ctx.clone();
    let live = crate::settings::SheetFontChoice {
        points: 24.0,
        ..crate::settings::SheetFontChoice::default()
    };
    let source = harness.state().source_font.clone();
    harness.state_mut().set_sheet_fonts(&ctx, live, source);
    harness.step();
    harness.step();
    assert!(bar_height(&harness) > CHROME_CONTROL_HEIGHT);
}

#[test]
// In Markdown source the bar shows a space reference as the faint space mark, and a click
// on the text after it puts the caret after the whole reference in the source.
fn formula_bar_preview_shows_space_references_as_marks() {
    let preview = super::FormulaBarPreview::new("&#32;a<br>b", None, true, FontId::default());
    assert_eq!(preview.shown, "·a<br>b");
    let faint = preview
        .faint
        .iter()
        .map(|range| preview.shown[range.clone()].to_owned())
        .collect::<Vec<_>>();
    assert_eq!(faint, ["·", "<br>"]);
    // `·` is source character 0, `a` is 5, and the end of the text is its length.
    assert_eq!(preview.source_char(0), 0);
    assert_eq!(preview.source_char(1), 5);
    assert_eq!(preview.source_char(7), "&#32;a<br>b".chars().count());
}

#[test]
// A window without a document has no formula bar. When a document arrives, the header grows
// in the same frame; egui clips a panel to its height from the last pass, so the formula bar
// was cut off and its place left unpainted (black) for one frame. That frame is laid out again.
fn formula_bar_is_painted_in_the_first_frame_with_a_document() {
    let directory = scenario::ScenarioDirectory::new();
    let mut harness = scenario::scenario_harness(directory.0.join("settings.json"));
    harness.run_steps(3);
    let startup = harness
        .state()
        .workspace
        .active_document
        .expect("the startup document");
    harness.state_mut().close_document_now(startup);
    harness.run_steps(3);
    assert!(painted_galleys(harness.output(), "A1").is_empty());

    harness
        .state_mut()
        .create_new_document("next".to_owned())
        .expect("a new document");
    harness.step();
    let name_box = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) if text.galley.job.text == "A1" => Some((
                clipped.clip_rect,
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .expect("the name box shows A1");
    assert!(
        name_box.0.contains_rect(name_box.1),
        "the name box is inside its clip: {name_box:?}"
    );
}
