use super::scenario_tests::{ScenarioDirectory, queue_open_and_wait, scenario_harness, send_batch};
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

/// Returns the first section format of the painted text that reads exactly `label`.
fn painted_format(harness: &AppHarness, label: &str) -> egui::TextFormat {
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
                .map(|section| section.format.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} is painted"))
}

#[test]
/// Live Editing shows a formula's value in purple without an underline, an error in red, and
/// a link in blue with an underline; Source Editing shows the formula in the normal colour.
fn formulas_and_links_have_their_own_colours() {
    let directory = ScenarioDirectory::new();
    let path = directory.0.join("colours.md");
    fs::write(
        &path,
        "| a | b | c |\n| --- | --- | --- |\n| alpha | =A2&\"!\" | =1/0 |\n| [site](https://example.com) |  |  |\n",
    )
    .expect("write the input file");
    let mut harness = scenario_harness(directory.0.join("settings.json"));
    queue_open_and_wait(&mut harness, path);
    settle(&mut harness, 40);
    let document_id = harness.state().workspace.active_document().unwrap().id;
    let palette = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals);
    assert_ne!(palette.formula, palette.foreground);
    assert_ne!(palette.formula, palette.link);

    assert_eq!(painted_format(&harness, "alpha").color, palette.foreground);
    let formula = painted_format(&harness, "alpha!");
    assert_eq!(formula.color, palette.formula);
    assert_eq!(formula.underline, egui::Stroke::NONE);
    assert_eq!(painted_format(&harness, "#DIV/0!").color, palette.error);
    let link = painted_format(&harness, "site");
    assert_eq!(link.color, palette.link);
    assert_eq!(link.underline.color, palette.link);
    assert!(link.underline.width > 0.0);

    let ctx = harness.ctx.clone();
    harness.state_mut().set_display_mode(
        document_id,
        crate::document::DocumentDisplayMode::Source,
        &ctx,
    );
    settle(&mut harness, 10);
    assert_eq!(
        painted_format(&harness, "=A2&\"!\"").color,
        palette.foreground
    );
}
