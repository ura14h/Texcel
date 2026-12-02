use super::*;

/// Lays out `text` with whitespace marks the way a cell does, in black.
fn marked_galley(ctx: &egui::Context, text: &str) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat {
        color: Color32::BLACK,
        ..Default::default()
    };
    append_visible_text(&mut job, text, format, true, &[]);
    ctx.fonts_mut(|fonts| fonts.layout_job(job))
}

#[test]
// The marks the fonts lack are laid out unseen and found again, in order and in their faint
// colour, so they can be drawn as lines where their characters stand.
fn marks_without_glyphs_are_found_in_their_places() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let galley = marked_galley(&ctx, "a\tb\u{00a0}c\u{200b}d\ne");
    let boxes = mark_boxes(&galley, Pos2::ZERO);
    assert_eq!(
        boxes.iter().map(|(mark, _, _)| *mark).collect::<String>(),
        "⇥⍽⟂↲"
    );
    let faint = faint_mark_color(Color32::BLACK);
    assert!(boxes.iter().all(|(_, _, color)| *color == faint));
    // Each box follows the one before it on the first line; the line break ends that line.
    for pair in boxes[..3].windows(2) {
        assert!(pair[0].1.right() <= pair[1].1.left() + 0.01, "{boxes:?}");
    }
    assert!(
        boxes
            .iter()
            .all(|(_, rect, _)| rect.width() > 0.0 && rect.height() > 0.0)
    );
    // The unseen characters themselves are not painted.
    assert!(
        galley
            .job
            .sections
            .iter()
            .any(|section| { section.format.color == Color32::TRANSPARENT })
    );
}

#[test]
// The placeholder letters typed as content are text, not marks of Texcel's.
fn typed_placeholder_letters_are_not_drawn_as_marks() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let galley = marked_galley(&ctx, "ntsz");
    assert!(mark_boxes(&galley, Pos2::ZERO).is_empty());
}
