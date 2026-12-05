use super::*;

#[cfg(test)]
#[path = "markdown_text_layout_test.rs"]
mod tests;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MarkdownInlineStyle {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) strike: bool,
    pub(super) code: bool,
    pub(super) link: bool,
}

/// Adds Markdown source text to the cell layout job.
pub(super) fn append_markdown_layout_text(
    job: &mut egui::text::LayoutJob,
    text: &str,
    (color, link_color): (Color32, Color32),
    font_size: f32,
    style: MarkdownInlineStyle,
    show_invisibles: bool,
) {
    // Links are blue and underlined, whatever the cell's text colour.
    let color = if style.link { link_color } else { color };
    let mut format = egui::TextFormat {
        font_id: FontId::new(
            font_size,
            if style.code {
                grid_mono_font_family(style.bold)
            } else {
                grid_font_family(style.bold)
            },
        ),
        color,
        italics: style.italic,
        strikethrough: if style.strike {
            strike_marker(color)
        } else {
            Stroke::NONE
        },
        ..Default::default()
    };
    if style.code {
        format.background = inline_code_background(color);
    }
    if style.link {
        format.underline = underline_marker(color);
    }
    append_visible_text(job, text, format, show_invisibles, &[]);
}

/// Marks struck-through text without letting egui draw the line: egui places it at the
/// middle of the first font's line box, which Noto's tall ascent puts above Latin lowercase.
/// [`paint_strikethroughs`] draws it through the glyphs as they are drawn.
pub(crate) fn strike_marker(color: Color32) -> Stroke {
    Stroke::new(0.0, color)
}

// Reports whether a section stroke is the strikethrough marker.
fn is_strike_marker(stroke: Stroke) -> bool {
    stroke.width == 0.0 && stroke.color != Color32::TRANSPARENT
}

/// Marks link text as underlined without letting egui draw the line: egui places it at the
/// bottom of the line box, which Noto makes tall enough that a cell's clip cuts it off.
/// [`paint_underlines`] draws it just below the baseline instead.
pub(crate) fn underline_marker(color: Color32) -> Stroke {
    Stroke::new(0.0, color)
}

// Reports whether a format carries the underline marker. Invisible marks also keep their
// colour in a zero-width underline, but their own text colour is transparent.
fn is_underline_marker(format: &egui::TextFormat) -> bool {
    format.underline.width == 0.0
        && format.underline.color != Color32::TRANSPARENT
        && format.color != Color32::TRANSPARENT
}

/// Where the underline sits below the baseline, as a share of the font size (Noto's own
/// underline position is 0.125 em).
const UNDERLINE_OFFSET: f32 = 0.125;

/// Draws the underline of marked text just below the baseline of its glyphs.
pub(crate) fn paint_underlines(painter: &egui::Painter, galley: &egui::Galley, galley_pos: Pos2) {
    let job = &galley.job;
    if !job
        .sections
        .iter()
        .any(|section| is_underline_marker(&section.format))
    {
        return;
    }
    let mut sections = GlyphSections::new(job);
    for placed in &galley.rows {
        // One underlined run: left, right, lowest line position, line stroke.
        let mut run: Option<(f32, f32, f32, Stroke)> = None;
        let finish = |run: Option<(f32, f32, f32, Stroke)>| {
            if let Some((left, right, y, stroke)) = run {
                let origin = galley_pos + placed.pos.to_vec2();
                painter.line_segment(
                    [
                        Pos2::new(origin.x + left, origin.y + y),
                        Pos2::new(origin.x + right, origin.y + y),
                    ],
                    stroke,
                );
            }
        };
        for glyph in &placed.row.glyphs {
            let format = &job.sections[sections.section_of(glyph)].format;
            if !is_underline_marker(format) {
                finish(run.take());
                continue;
            }
            let size = format.font_id.size;
            let stroke = Stroke::new((size / GRID_TEXT_SIZE).max(1.0), format.underline.color);
            let y = glyph.pos.y + size * UNDERLINE_OFFSET;
            match &mut run {
                Some((_, right, run_y, run_stroke)) if *run_stroke == stroke => {
                    *right = glyph.max_x();
                    *run_y = run_y.max(y);
                }
                _ => {
                    finish(run.take());
                    run = Some((glyph.pos.x, glyph.max_x(), y, stroke));
                }
            }
        }
        finish(run.take());
        if placed.ends_with_newline {
            sections.skip_newline();
        }
    }
}

/// Finds the layout section of each glyph of a galley, visited in order. Glyphs do not
/// carry their section, so each is matched to its character in the job's text.
pub(super) struct GlyphSections<'a> {
    job: &'a egui::text::LayoutJob,
    characters: Vec<(usize, char)>,
    next_char: usize,
    section: usize,
}

impl<'a> GlyphSections<'a> {
    pub(super) fn new(job: &'a egui::text::LayoutJob) -> Self {
        Self {
            job,
            characters: job.text.char_indices().collect(),
            next_char: 0,
            section: 0,
        }
    }

    /// The section of the next glyph; an overflow mark keeps the last section.
    pub(super) fn section_of(&mut self, glyph: &egui::epaint::text::Glyph) -> usize {
        let characters = &self.characters;
        if let Some(offset) = characters[self.next_char.min(characters.len())..]
            .iter()
            .take(4)
            .position(|(_, character)| *character == glyph.chr)
        {
            let byte = characters[self.next_char + offset].0;
            self.next_char += offset + 1;
            while self.section + 1 < self.job.sections.len()
                && self.job.sections[self.section].byte_range.end.0 <= byte
            {
                self.section += 1;
            }
        }
        self.section
    }

    /// Steps over the line break that ends a row; it has no glyph of its own.
    pub(super) fn skip_newline(&mut self) {
        if self
            .characters
            .get(self.next_char)
            .is_some_and(|(_, character)| *character == '\n')
        {
            self.next_char += 1;
        }
    }
}

/// Draws the strikethrough of marked text through the middle of its drawn glyphs.
pub(crate) fn paint_strikethroughs(
    painter: &egui::Painter,
    galley: &egui::Galley,
    galley_pos: Pos2,
) {
    let job = &galley.job;
    if !job
        .sections
        .iter()
        .any(|section| is_strike_marker(section.format.strikethrough))
    {
        return;
    }
    let mut sections = GlyphSections::new(job);
    for placed in &galley.rows {
        // One struck run: left, right, sum of glyph middles, glyph count, line stroke.
        let mut run: Option<(f32, f32, f32, f32, Stroke)> = None;
        let finish = |run: Option<(f32, f32, f32, f32, Stroke)>| {
            if let Some((left, right, middle_sum, count, stroke)) = run
                && count > 0.0
            {
                let y = galley_pos.y + placed.pos.y + middle_sum / count;
                let x = galley_pos.x + placed.pos.x;
                painter.line_segment([Pos2::new(x + left, y), Pos2::new(x + right, y)], stroke);
            }
        };
        for glyph in &placed.row.glyphs {
            let format = &job.sections[sections.section_of(glyph)].format;
            if !is_strike_marker(format.strikethrough) {
                finish(run.take());
                continue;
            }
            let stroke = Stroke::new(
                (format.font_id.size / GRID_TEXT_SIZE).max(1.0),
                format.strikethrough.color,
            );
            // The middle of the drawn glyph, or of its line box for a blank.
            let middle = if glyph.uv_rect.is_nothing() {
                glyph.pos.y - glyph.font_ascent + glyph.font_height * 0.5
            } else {
                glyph.pos.y + glyph.uv_rect.offset.y + glyph.uv_rect.size.y * 0.5
            };
            let inked = !glyph.uv_rect.is_nothing();
            match &mut run {
                Some((_, right, middle_sum, count, run_stroke)) if *run_stroke == stroke => {
                    *right = glyph.max_x();
                    if inked {
                        *middle_sum += middle;
                        *count += 1.0;
                    }
                }
                _ => {
                    finish(run.take());
                    run = Some((
                        glyph.pos.x,
                        glyph.max_x(),
                        if inked { middle } else { 0.0 },
                        if inked { 1.0 } else { 0.0 },
                        stroke,
                    ));
                }
            }
        }
        finish(run.take());
        if placed.ends_with_newline {
            sections.skip_newline();
        }
    }
}

/// Keeps inline code behind both light and dark grid text colors.
pub(super) fn inline_code_background(foreground: Color32) -> Color32 {
    let brightness = (0.299 * f32::from(foreground.r())
        + 0.587 * f32::from(foreground.g())
        + 0.114 * f32::from(foreground.b()))
        / 255.0;
    if brightness > 0.5 {
        Color32::from_gray(48)
    } else {
        Color32::from_gray(235)
    }
}

/// How strongly marks that are not content are drawn, relative to the text colour.
const FAINT_MARK_OPACITY: f32 = 0.4;

/// The colour of marks that stand for something other than content: the whitespace marks,
/// the formula bar's line-break mark, and `<br>` in Markdown source.
pub(crate) fn faint_mark_color(color: Color32) -> Color32 {
    color.gamma_multiply(FAINT_MARK_OPACITY)
}

/// Appends `text` to `job`, adding marks for spaces and line endings when `show_invisibles`
/// is on. The marks and the `faint` byte ranges of `text` are drawn in a faint colour.
pub(super) fn append_visible_text(
    job: &mut egui::text::LayoutJob,
    text: &str,
    format: egui::TextFormat,
    show_invisibles: bool,
    source_marks: &[(std::ops::Range<usize>, SourceMark)],
) {
    let faint_format = egui::TextFormat {
        color: faint_mark_color(format.color),
        ..format.clone()
    };
    // Marks the fonts lack are laid out unseen and drawn as lines by `paint_text_marks`.
    let mut shape_format = faint_format.clone();
    shape_mark_format(&mut shape_format);
    let mut run = String::new();
    let mut run_kind = RunKind::Text;
    let format_of = |kind: RunKind| match kind {
        RunKind::Text => format.clone(),
        RunKind::Faint => faint_format.clone(),
        RunKind::Shape => shape_format.clone(),
    };
    // Lays out one finished run; marks drawn as lines take their placeholders' places.
    let append = |job: &mut egui::text::LayoutJob, run: &str, kind: RunKind| {
        if kind == RunKind::Shape {
            job.append(&shape_mark_placeholders(run), 0.0, format_of(kind));
        } else {
            job.append(run, 0.0, format_of(kind));
        }
    };
    // Starts a new run whenever the kind of text changes.
    let mut push = |job: &mut egui::text::LayoutJob, piece: &str, kind: RunKind| {
        if kind != run_kind && !run.is_empty() {
            append(job, &run, run_kind);
            run.clear();
        }
        run_kind = kind;
        run.push_str(piece);
    };
    let mut characters = text.char_indices().peekable();
    // The end of a source mark whose characters are already shown by its symbol.
    let mut skip_until = 0;
    while let Some((index, character)) = characters.next() {
        if index < skip_until {
            continue;
        }
        // Markdown source: `<br>` stays faint text; a space or tab reference shows the
        // space or tab mark in its place, whether or not invisible characters are shown.
        if let Some((range, mark)) = source_marks.iter().find(|(range, _)| range.start == index) {
            match mark {
                SourceMark::LineBreak => push(job, &text[range.clone()], RunKind::Faint),
                SourceMark::Space => push(job, "·", RunKind::Faint),
                SourceMark::Tab => push(job, "⇥", RunKind::Shape),
            }
            skip_until = range.end;
            continue;
        }
        let mark = match character {
            _ if !show_invisibles => None,
            ' ' => Some("·"),
            '\t' => Some("⇥"),
            '\n' => Some("↲\n"),
            '\r' => {
                if characters.peek().is_some_and(|(_, next)| *next == '\n') {
                    characters.next();
                }
                Some("↲\n")
            }
            '\u{00a0}' => Some("⍽"),
            '\u{200b}' => Some("⟂"),
            _ => None,
        };
        match mark {
            Some(mark) if mark.starts_with(SHAPE_MARKS) => push(job, mark, RunKind::Shape),
            Some(mark) => push(job, mark, RunKind::Faint),
            None => push(job, character.encode_utf8(&mut [0; 4]), RunKind::Text),
        }
    }
    if !run.is_empty() || job.sections.is_empty() {
        append(job, &run, run_kind);
    }
}

/// How one run of [`append_visible_text`] is drawn.
#[derive(Clone, Copy, Eq, PartialEq)]
enum RunKind {
    Text,
    Faint,
    Shape,
}

/// Uses the grid monospace font for code text.
pub(crate) fn apply_grid_monospace(job: &mut egui::text::LayoutJob) {
    for section in &mut job.sections {
        section.format.font_id.family = if section.format.font_id.family == grid_font_family(true) {
            grid_mono_font_family(true)
        } else {
            grid_mono_font_family(false)
        };
    }
}

/// Switches every text run to the bold grid fonts, keeping monospace runs monospace.
pub(crate) fn apply_grid_bold(job: &mut egui::text::LayoutJob) {
    for section in &mut job.sections {
        let family = &mut section.format.font_id.family;
        if *family == grid_font_family(false) {
            *family = grid_font_family(true);
        } else if *family == grid_mono_font_family(false) {
            *family = grid_mono_font_family(true);
        }
    }
}

/// Returns the font family for general grid text.
pub(crate) fn grid_font_family(bold: bool) -> FontFamily {
    FontFamily::Name(if bold {
        "texcel-grid-bold".into()
    } else {
        "texcel-grid-regular".into()
    })
}

/// Returns the font family for monospaced grid text.
pub(crate) fn grid_mono_font_family(bold: bool) -> FontFamily {
    FontFamily::Name(if bold {
        "texcel-grid-mono-bold".into()
    } else {
        "texcel-grid-mono-regular".into()
    })
}

/// How a cell's text is laid out: its style, default colour, column width, and invisible marks.
#[derive(Clone, Copy)]
pub(crate) struct CellTextFormat<'a> {
    pub(crate) style: &'a CellTextStyle,
    /// The colour used when the cell style does not set one.
    pub(crate) color: Color32,
    /// The colour of link text in Live Editing.
    pub(crate) link_color: Color32,
    pub(crate) width: f32,
    pub(crate) show_invisibles: bool,
    /// Whether the text is a Markdown cell's source, whose `<br>` tags and space and tab
    /// references are drawn as faint marks.
    pub(crate) markdown_source: bool,
    /// Grid scale applied to the font size and the text inset; 1.0 outside the grid.
    pub(crate) scale: f32,
}

/// Size of grid text in points. Edited cells carry no font size of their own.
pub(super) const GRID_TEXT_SIZE: f32 = 14.0;

/// Builds the text layout for one plain grid cell.
pub(crate) fn cell_layout_job(
    text: &str,
    format: CellTextFormat<'_>,
) -> (egui::text::LayoutJob, Color32) {
    let CellTextFormat {
        style,
        color,
        width,
        show_invisibles,
        markdown_source,
        scale,
        ..
    } = format;
    let mut job = egui::text::LayoutJob {
        halign: match style.alignment {
            Some(HorizontalAlignment::Center) => egui::Align::Center,
            Some(HorizontalAlignment::Right) => egui::Align::Max,
            _ => egui::Align::Min,
        },
        ..Default::default()
    };
    job.wrap.max_width = if style.wrap_text {
        (width - 10.0 * scale).max(1.0)
    } else {
        f32::INFINITY
    };
    job.wrap.max_rows = if style.wrap_text { 256 } else { 1 };
    let text_format = egui::TextFormat {
        font_id: FontId::new(GRID_TEXT_SIZE * scale, grid_font_family(false)),
        color,
        ..Default::default()
    };
    // In Markdown source, `<br>` and the references for spaces and tabs stand for what
    // they make, so they are drawn as faint marks.
    let marks = if markdown_source && !text.starts_with('=') {
        crate::markdown_adapter::markdown_source_marks(text)
    } else {
        Vec::new()
    };
    append_visible_text(&mut job, text, text_format, show_invisibles, &marks);
    (job, color)
}
