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
    color: Color32,
    font_size: f32,
    style: MarkdownInlineStyle,
    show_invisibles: bool,
) {
    let color = if style.link {
        Color32::from_rgb(5, 99, 193)
    } else {
        color
    };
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
        format.underline = Stroke::new(1.0, color);
    }
    let text = visualize_invisibles(text, show_invisibles);
    job.append(text.as_ref(), 0.0, format);
}

/// Marks struck-through text without letting egui draw the line: egui places it from the
/// first font's metrics, which misses Japanese glyphs that the baseline tweak moves.
/// [`paint_strikethroughs`] draws it through the glyphs as they are drawn.
pub(crate) fn strike_marker(color: Color32) -> Stroke {
    Stroke::new(0.0, color)
}

// Reports whether a section stroke is the strikethrough marker.
fn is_strike_marker(stroke: Stroke) -> bool {
    stroke.width == 0.0 && stroke.color != Color32::TRANSPARENT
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
    let characters = job.text.char_indices().collect::<Vec<_>>();
    let mut next_char = 0;
    let mut section = 0;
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
            // Match the glyph to its character; an overflow mark keeps the last section.
            if let Some(offset) = characters[next_char.min(characters.len())..]
                .iter()
                .take(4)
                .position(|(_, character)| *character == glyph.chr)
            {
                let byte = characters[next_char + offset].0;
                next_char += offset + 1;
                while section + 1 < job.sections.len()
                    && job.sections[section].byte_range.end.0 <= byte
                {
                    section += 1;
                }
            }
            let format = &job.sections[section].format;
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
        if placed.ends_with_newline
            && characters
                .get(next_char)
                .is_some_and(|(_, character)| *character == '\n')
        {
            next_char += 1;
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

/// Adds display markers for spaces and line endings.
pub(super) fn visualize_invisibles(text: &str, enabled: bool) -> std::borrow::Cow<'_, str> {
    if !enabled {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut visible = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            ' ' => visible.push('·'),
            '\t' => visible.push('⇥'),
            '\n' => visible.push_str("↲\n"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                visible.push_str("↲\n");
            }
            '\u{00a0}' => visible.push('⍽'),
            '\u{200b}' => visible.push('⟂'),
            other => visible.push(other),
        }
    }
    std::borrow::Cow::Owned(visible)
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
    pub(crate) width: f32,
    pub(crate) show_invisibles: bool,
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
        scale,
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
    let visible_text = visualize_invisibles(text, show_invisibles);
    job.append(visible_text.as_ref(), 0.0, text_format);
    (job, color)
}
