use super::*;

use crate::markdown_adapter::{RichStyle, RichText};

/// Most lines the formula bar grows to while editing; longer text scrolls inside it.
const FORMULA_BAR_MAX_LINES: f32 = 5.0;

/// Draws the requested editor and keeps its shared text behavior. `rich` is the styled
/// text the editor started this frame with; `None` draws plain source text.
pub(super) fn show_cell_edit_widget(
    ui: &mut egui::Ui,
    text: &mut String,
    id: Id,
    widget: CellEditWidget,
    rich: Option<&RichText>,
) -> egui::text_edit::TextEditOutput {
    match widget {
        CellEditWidget::Cell { width } => {
            let font_size = egui::TextStyle::Body.resolve(ui.style()).size;
            let mut layouter = edit_layouter(rich, EditFont::Grid(font_size));
            // Enter commits through the app's key handling; Alt+Enter inserts line breaks.
            egui::TextEdit::multiline(text)
                .id(id)
                .return_key(None)
                .desired_rows(1)
                .desired_width(width)
                .frame(egui::Frame::NONE)
                .layouter(&mut layouter)
                .show(ui)
        }
        CellEditWidget::FormulaBar { width, height } => {
            ui.scope(|ui| {
                let radius = egui::CornerRadius::same(FORMULA_BAR_CORNER_RADIUS);
                let visuals = ui.visuals_mut();
                visuals.widgets.noninteractive.corner_radius = radius;
                visuals.widgets.inactive.corner_radius = radius;
                visuals.widgets.hovered.corner_radius = radius;
                visuals.widgets.active.corner_radius = radius;
                visuals.widgets.open.corner_radius = radius;
                let font = formula_bar_font();
                let max_height = formula_bar_max_height(ui, height);
                let mut layouter = edit_layouter(rich, EditFont::FormulaBar);
                // One line keeps the bar's height; more lines grow it, then scroll inside.
                egui::ScrollArea::vertical()
                    .id_salt(id.with("formula_bar_scroll"))
                    .min_scrolled_height(height)
                    .max_height(max_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::TextEdit::multiline(text)
                            .id(id)
                            .return_key(None)
                            .desired_rows(1)
                            .desired_width(width)
                            .font(font)
                            .margin(egui::Margin::symmetric(8, 0))
                            .align(Align2::LEFT_CENTER)
                            .min_size(Vec2::new(width, height))
                            .layouter(&mut layouter)
                            .show(ui)
                    })
                    .inner
            })
            .inner
        }
    }
}

/// Returns the tallest the formula bar editor grows before its text scrolls.
pub(in crate::ui) fn formula_bar_max_height(ui: &egui::Ui, one_line_height: f32) -> f32 {
    let line_height = ui.fonts_mut(|fonts| fonts.row_height(&formula_bar_font()))
        + ui.spacing().extra_text_line_spacing;
    one_line_height.max(line_height * FORMULA_BAR_MAX_LINES)
}

/// Replaces line-ending characters with `↲` one for one, so caret positions stay the same.
/// The formula bar shows its one-line text this way while it is not being edited.
pub(in crate::ui) fn line_break_markers(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\n' | '\r' => '↲',
            other => other,
        })
        .collect()
}

// The fonts an editor draws with: the sheet font at a size, or the formula bar font.
#[derive(Clone, Copy)]
enum EditFont {
    Grid(f32),
    FormulaBar,
}

// Lays out editor text, drawing each character in its live-editing style.
fn edit_layouter(
    rich: Option<&RichText>,
    font: EditFont,
) -> impl FnMut(&egui::Ui, &dyn egui::TextBuffer, f32) -> std::sync::Arc<egui::Galley> + '_ {
    move |ui, text, wrap_width| {
        let text = text.as_str();
        let color = ui
            .visuals()
            .override_text_color
            .unwrap_or_else(|| ui.visuals().widgets.inactive.text_color());
        let styles = rich.map(|rich| frame_styles(rich, text));
        let job = styled_layout_job(ui, text, styles.as_deref(), font, color, wrap_width);
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}

/// Lays out the formula bar's one-line preview with the cell's live-editing styles.
/// `styles` has one entry per character of `text`; `None` draws plain text.
pub(in crate::ui) fn formula_bar_preview_job(
    ui: &egui::Ui,
    text: &str,
    styles: Option<&[RichStyle]>,
    color: Color32,
) -> egui::text::LayoutJob {
    styled_layout_job(ui, text, styles, EditFont::FormulaBar, color, f32::INFINITY)
}

// Builds a layout job that draws runs of equal style with the matching fonts and marks.
fn styled_layout_job(
    ui: &egui::Ui,
    text: &str,
    styles: Option<&[RichStyle]>,
    font: EditFont,
    color: Color32,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let (size, monospace) = match font {
        EditFont::Grid(size) => (size, false),
        EditFont::FormulaBar => (formula_bar_font().size, true),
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
    let mut start = 0;
    while start < characters.len() {
        let style = style_at(start);
        let mut end = start + 1;
        while end < characters.len() && style_at(end) == style {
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
            format.strikethrough = Stroke::new(1.0, color);
        }
        if style.code {
            format.background = inline_code_background(color);
        }
        if link {
            format.underline = Stroke::new(1.0, color);
        }
        job.append(&text[byte_start..byte_end], 0.0, format);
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
