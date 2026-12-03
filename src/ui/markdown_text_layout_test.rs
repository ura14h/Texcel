use super::*;

#[test]
// Uses a dark code chip for bright text and a light chip for dark text.
fn inline_code_background_tracks_the_cell_text_color() {
    let mut dark_job = egui::text::LayoutJob::default();
    append_markdown_layout_text(
        &mut dark_job,
        "literal",
        (Color32::WHITE, Color32::BLUE),
        14.0,
        MarkdownInlineStyle {
            code: true,
            ..MarkdownInlineStyle::default()
        },
        false,
    );
    assert_eq!(
        dark_job.sections[0].format.background,
        Color32::from_gray(48)
    );

    let mut light_job = egui::text::LayoutJob::default();
    append_markdown_layout_text(
        &mut light_job,
        "literal",
        (Color32::BLACK, Color32::BLUE),
        14.0,
        MarkdownInlineStyle {
            code: true,
            ..MarkdownInlineStyle::default()
        },
        false,
    );
    assert_eq!(
        light_job.sections[0].format.background,
        Color32::from_gray(235)
    );
}

// Returns the text of each section whose colour is `color`.
fn sections_in(job: &egui::text::LayoutJob, color: Color32) -> Vec<&str> {
    job.sections
        .iter()
        .filter(|section| section.format.color == color)
        .map(|section| &job.text[section.byte_range.start.0..section.byte_range.end.0])
        .collect()
}

#[test]
// Whitespace marks are not content, so they are drawn faint while the text keeps its colour.
fn invisible_marks_are_drawn_faint() {
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat {
        color: Color32::BLACK,
        ..Default::default()
    };
    append_visible_text(&mut job, "a b\tc\nd", format, true, &[]);
    // The tab and line-break marks have no glyphs; unseen letters keep their places.
    assert_eq!(job.text, "a·btcn\nd");
    assert_eq!(sections_in(&job, Color32::BLACK), ["a", "b", "c", "d"]);
    assert_eq!(sections_in(&job, faint_mark_color(Color32::BLACK)), ["·"]);
    assert_eq!(sections_in(&job, Color32::TRANSPARENT), ["t", "n\n"]);
}

#[test]
// In source editing a Markdown cell's `<br>` stands for a line break, so it is drawn faint.
// An escaped tag is text and keeps the text colour.
fn markdown_source_br_tags_are_drawn_faint() {
    let style = CellTextStyle {
        wrap_text: false,
        alignment: None,
    };
    let format = |markdown_source| CellTextFormat {
        style: &style,
        color: Color32::BLACK,
        link_color: Color32::BLUE,
        width: 200.0,
        show_invisibles: false,
        markdown_source,
        scale: 1.0,
    };
    let (job, _) = cell_layout_job(r"a<br>b\<br>c", format(true));
    assert_eq!(
        sections_in(&job, faint_mark_color(Color32::BLACK)),
        ["<br>"]
    );
    assert_eq!(sections_in(&job, Color32::BLACK), ["a", r"b\<br>c"]);
    // CSV text has no Markdown, so the same characters are content.
    let (job, _) = cell_layout_job("a<br>b", format(false));
    assert_eq!(sections_in(&job, Color32::BLACK), ["a<br>b"]);
}

#[test]
// In source editing, the references Texcel writes for spaces and tabs at the ends of a value
// show as the faint space and tab marks, even with invisible characters hidden.
fn space_and_tab_references_show_as_faint_marks_in_source() {
    let style = CellTextStyle {
        wrap_text: false,
        alignment: None,
    };
    let format = CellTextFormat {
        style: &style,
        color: Color32::BLACK,
        link_color: Color32::BLUE,
        width: 200.0,
        show_invisibles: false,
        markdown_source: true,
        scale: 1.0,
    };
    let (job, _) = cell_layout_job("&#32;a&#9;b<br>c", format);
    // The tab mark has no glyph: an unseen `t` keeps its place and it is drawn as lines.
    assert_eq!(job.text, "·atb<br>c");
    assert_eq!(sections_in(&job, Color32::BLACK), ["a", "b", "c"]);
    assert_eq!(
        sections_in(&job, faint_mark_color(Color32::BLACK)),
        ["·", "<br>"]
    );
    assert_eq!(sections_in(&job, Color32::TRANSPARENT), ["t"]);
}
