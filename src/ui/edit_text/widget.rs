use super::*;

use crate::markdown_adapter::{RichStyle, RichText};

/// Most lines the formula bar grows to while editing; longer text scrolls inside it.
const FORMULA_BAR_MAX_LINES: f32 = 5.0;

/// Space between the formula bar's scroll bar and the right side of its frame.
const FORMULA_BAR_SCROLL_INSET: f32 = 3.0;

/// Draws the requested editor and keeps its shared text behavior. `rich` is the styled
/// text the editor started this frame with; `None` draws plain source text.
pub(super) fn show_cell_edit_widget(
    ui: &mut egui::Ui,
    text: &mut String,
    id: Id,
    widget: CellEditWidget,
    rich: Option<&RichText>,
) -> egui::text_edit::TextEditOutput {
    // Source being edited shows its line-breaking `<br>` tags faint; formulas are not Markdown.
    let faint_breaks = rich.is_none() && widget.markdown();
    match widget {
        CellEditWidget::Cell { width, .. } => {
            let font_size = egui::TextStyle::Body.resolve(ui.style()).size;
            let mut layouter = edit_layouter(rich, EditFont::Grid(font_size), faint_breaks);
            // Enter commits through the app's key handling; Alt+Enter inserts line breaks.
            let output = egui::TextEdit::multiline(text)
                .id(id)
                .return_key(None)
                .desired_rows(1)
                .desired_width(width)
                .frame(egui::Frame::NONE)
                .layouter(&mut layouter)
                .show(ui);
            paint_editor_strikethroughs(ui, &output);
            output
        }
        CellEditWidget::FormulaBar {
            width,
            height,
            font,
            ..
        } => {
            let line_height = ui.fonts_mut(|fonts| fonts.row_height(&font))
                + ui.spacing().extra_text_line_spacing;
            // The first line sits where the one-line bar shows it; more lines go below it.
            let vertical = ((height - line_height) * 0.5).max(0.0).round() as i8;
            let max_height = formula_bar_max_height(ui, height, &font);
            let mut layouter =
                edit_layouter(rich, EditFont::FormulaBar(font.clone()), faint_breaks);
            // When the text is taller than the editor, a solid scroll bar shows it at all
            // times, and without the edge fade every line keeps its colour.
            let mut scroll = egui::style::ScrollStyle::solid();
            scroll.dormant_background_opacity = scroll.active_background_opacity;
            scroll.dormant_handle_opacity = scroll.active_handle_opacity;
            scroll.fade.strength = 0.0;
            // Keep the bar off the frame's right side, inside its rounded corners.
            scroll.bar_outer_margin = FORMULA_BAR_SCROLL_INSET;
            // The text leaves room for the bar, so the bar stays inside the frame.
            let bar_space = scroll.bar_width + scroll.bar_inner_margin + scroll.bar_outer_margin;
            let text_width = (width - 16.0 - bar_space).max(0.0);
            // The frame goes around the scrolling area, so it stays whole while lines scroll.
            let background = ui.painter().add(egui::Shape::Noop);
            // The editor may float in an area that starts at its last size, so give it room
            // to grow; only what it uses is allocated.
            let output = ui
                .allocate_ui(Vec2::new(width, max_height), |ui| {
                    ui.spacing_mut().scroll = scroll;
                    egui::ScrollArea::vertical()
                        .id_salt(id.with("formula_bar_scroll"))
                        .min_scrolled_height(height)
                        .max_height(max_height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let output = egui::TextEdit::multiline(text)
                                .id(id)
                                .return_key(None)
                                .desired_rows(1)
                                .desired_width(text_width)
                                .font(font)
                                .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                                    left: 8,
                                    right: 8,
                                    top: vertical,
                                    bottom: vertical,
                                }))
                                .min_size(Vec2::new(text_width + 16.0, height))
                                .layouter(&mut layouter)
                                .show(ui);
                            paint_editor_strikethroughs(ui, &output);
                            output
                        })
                })
                .inner;
            let visuals = ui.visuals();
            let stroke = if output.inner.response.has_focus() {
                Stroke::new(1.0, visuals.selection.stroke.color)
            } else {
                Stroke::new(0.6, visuals.widgets.noninteractive.bg_stroke.color)
            };
            // The scroll area reports its largest viewport; the frame follows the shown text.
            let frame = Rect::from_min_size(
                output.inner_rect.min,
                Vec2::new(width, output.inner_rect.height().min(output.content_size.y)),
            );
            let corner = egui::CornerRadius::same(FORMULA_BAR_CORNER_RADIUS);
            ui.painter().set(
                background,
                egui::epaint::RectShape::filled(frame, corner, visuals.extreme_bg_color),
            );
            // The outline goes over the scroll bar, so the bar never hides part of it.
            ui.painter()
                .rect_stroke(frame, corner, stroke, egui::StrokeKind::Inside);
            output.inner
        }
    }
}

// Draws an editor's strikethrough through its drawn glyphs, inside the editor's text area.
fn paint_editor_strikethroughs(ui: &egui::Ui, output: &egui::text_edit::TextEditOutput) {
    paint_strikethroughs(
        &ui.painter().with_clip_rect(output.text_clip_rect),
        &output.galley,
        output.galley_pos,
    );
}

/// Returns the tallest the formula bar editor grows before its text scrolls: whole lines
/// plus the margins that keep the first line where the one-line bar shows it.
fn formula_bar_max_height(ui: &egui::Ui, one_line_height: f32, font: &FontId) -> f32 {
    let line_height =
        ui.fonts_mut(|fonts| fonts.row_height(font)) + ui.spacing().extra_text_line_spacing;
    let margins = (one_line_height - line_height).max(0.0).round();
    one_line_height.max(line_height * FORMULA_BAR_MAX_LINES + margins)
}

/// Replaces line-ending characters with `↲` one for one, so caret positions stay the same.
/// The formula bar shows its one-line text this way while it is not being edited. Returns the
/// marked text and the byte ranges of its marks, which are drawn faint.
pub(in crate::ui) fn line_break_markers(text: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut marked = String::with_capacity(text.len());
    let mut marks = Vec::new();
    for character in text.chars() {
        if matches!(character, '\n' | '\r') {
            let start = marked.len();
            marked.push('↲');
            marks.push(start..marked.len());
        } else {
            marked.push(character);
        }
    }
    (marked, marks)
}

// The fonts an editor draws with: the sheet font at a size, or the formula bar's font.
#[derive(Clone)]
enum EditFont {
    Grid(f32),
    FormulaBar(FontId),
}

// Lays out editor text, drawing each character in its live-editing style. With
// `faint_breaks`, the text is Markdown source and its `<br>` tags are drawn faint.
fn edit_layouter(
    rich: Option<&RichText>,
    font: EditFont,
    faint_breaks: bool,
) -> impl FnMut(&egui::Ui, &dyn egui::TextBuffer, f32) -> std::sync::Arc<egui::Galley> + '_ {
    move |ui, text, wrap_width| {
        let text = text.as_str();
        let color = ui
            .visuals()
            .override_text_color
            .unwrap_or_else(|| ui.visuals().widgets.inactive.text_color());
        let styles = rich.map(|rich| frame_styles(rich, text));
        let faint = if faint_breaks && !text.starts_with('=') {
            crate::markdown_adapter::markdown_break_ranges(text)
        } else {
            Vec::new()
        };
        let job = styled_layout_job(
            ui,
            text,
            StyledText {
                styles: styles.as_deref(),
                faint: &faint,
            },
            font.clone(),
            color,
            wrap_width,
        );
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}

/// Text to lay out with its per-character styles and the byte ranges drawn faint.
#[derive(Clone, Copy)]
pub(in crate::ui) struct StyledText<'a> {
    /// One entry per character of the text; `None` draws plain text.
    pub(in crate::ui) styles: Option<&'a [RichStyle]>,
    /// Byte ranges that are marks rather than content, such as `↲` or `<br>`.
    pub(in crate::ui) faint: &'a [std::ops::Range<usize>],
}

/// Lays out the formula bar's one-line preview with the cell's live-editing styles.
pub(in crate::ui) fn formula_bar_preview_job(
    ui: &egui::Ui,
    text: &str,
    styled: StyledText<'_>,
    font: FontId,
    color: Color32,
) -> egui::text::LayoutJob {
    styled_layout_job(
        ui,
        text,
        styled,
        EditFont::FormulaBar(font),
        color,
        f32::INFINITY,
    )
}

// Builds a layout job that draws runs of equal style with the matching fonts and marks.
fn styled_layout_job(
    ui: &egui::Ui,
    text: &str,
    StyledText { styles, faint }: StyledText<'_>,
    font: EditFont,
    color: Color32,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let (size, monospace) = match font {
        EditFont::Grid(size) => (size, false),
        // Source editing draws every character in the monospace font, as its cells do.
        EditFont::FormulaBar(font) => (font.size, font.family == grid_mono_font_family(false)),
    };
    let base_font = FontId::new(
        size,
        if monospace {
            grid_mono_font_family(false)
        } else {
            grid_font_family(false)
        },
    );
    let line_height =
        ui.fonts_mut(|fonts| fonts.row_height(&base_font)) + ui.spacing().extra_text_line_spacing;
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.keep_trailing_whitespace = true;
    let style_at = |index: usize| {
        styles
            .and_then(|styles| styles.get(index).copied())
            .unwrap_or_default()
    };
    let characters = text.char_indices().collect::<Vec<_>>();
    let faint_at = |index: usize| {
        let byte = characters[index].0;
        faint.iter().any(|range| range.contains(&byte))
    };
    let mut start = 0;
    while start < characters.len() {
        let style = style_at(start);
        let is_faint = faint_at(start);
        let mut end = start + 1;
        while end < characters.len() && style_at(end) == style && faint_at(end) == is_faint {
            end += 1;
        }
        let byte_start = characters[start].0;
        let byte_end = characters.get(end).map_or(text.len(), |(index, _)| *index);
        let link = style.link.is_some();
        let color = if link {
            Color32::from_rgb(5, 99, 193)
        } else {
            color
        };
        let color = if is_faint {
            faint_mark_color(color)
        } else {
            color
        };
        let mut format = egui::TextFormat {
            font_id: FontId::new(
                size,
                if monospace || style.code {
                    grid_mono_font_family(style.bold)
                } else {
                    grid_font_family(style.bold)
                },
            ),
            color,
            italics: style.italic,
            line_height: Some(line_height),
            ..Default::default()
        };
        if style.strike {
            format.strikethrough = strike_marker(color);
        }
        if style.code {
            format.background = inline_code_background(color);
        }
        if link {
            format.underline = Stroke::new(1.0, color);
        }
        let piece = &text[byte_start..byte_end];
        // A line-break mark has no glyph in the fonts; it is drawn as lines over its place.
        if is_faint
            && piece
                .chars()
                .all(|character| SHAPE_MARKS.contains(&character))
        {
            shape_mark_format(&mut format);
            job.append(&shape_mark_placeholders(piece), 0.0, format);
        } else {
            job.append(piece, 0.0, format);
        }
        start = end;
    }
    if characters.is_empty() {
        job.append(
            "",
            0.0,
            egui::TextFormat {
                font_id: base_font,
                color,
                line_height: Some(line_height),
                ..Default::default()
            },
        );
    }
    job
}

// Styles for the text the editor lays out this frame, which may already hold new typing.
fn frame_styles(rich: &RichText, text: &str) -> Vec<RichStyle> {
    if rich.text == text {
        return rich.styles.clone();
    }
    let (prefix, old_end, new_end) = crate::document::text_diff_range(&rich.text, text);
    let start = rich.text[..prefix].chars().count();
    let removed = rich.text[prefix..old_end].chars().count();
    let inserted = text[prefix..new_end].chars().count();
    let carried = start
        .checked_sub(1)
        .and_then(|index| rich.styles.get(index).copied())
        .unwrap_or_default();
    let mut styles = rich.styles.clone();
    let end = (start + removed).min(styles.len());
    styles.splice(start.min(end)..end, std::iter::repeat_n(carried, inserted));
    styles
}

#[cfg(test)]
#[path = "widget_test.rs"]
mod tests;
