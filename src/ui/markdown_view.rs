//! Draws GitHub-flavored Markdown with egui: the Help window and the document minimap.

use super::*;

#[path = "markdown_view/parse.rs"]
mod parse;
pub(crate) use parse::{Block, Inline, parse_markdown};
#[path = "markdown_view/table.rs"]
mod table;
#[cfg(test)]
use table::fit_column_widths;
use table::show_table;

#[cfg(test)]
#[path = "markdown_view_test.rs"]
mod tests;

/// Text size and spacing for one drawing of Markdown.
#[derive(Clone, Copy)]
pub(super) struct MarkdownViewStyle {
    /// Body text size; headings, gaps, and indents scale with it.
    pub(super) body_size: f32,
    /// Leaves each table as an empty box for the caller to label, instead of drawing cells.
    pub(super) table_placeholders: bool,
    /// The UI's fonts for Help, the sheet's for the minimap, which shows document content.
    pub(super) fonts: FontRole,
    /// How generously text and blocks are spaced.
    pub(super) layout: MarkdownLayout,
}

/// The spacing of a Markdown drawing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MarkdownLayout {
    /// Tight lines and gaps for the minimap, which shows as much of a document as it can.
    Compact,
    /// GitHub's reading layout for Help: 1.5 line height, a body-size gap between blocks,
    /// headings with room above, padded code, and tables with cell borders.
    Document,
}

/// GitHub's heading sizes relative to the body text, from level 1 to 6.
const DOCUMENT_HEADING_SCALES: [f32; 6] = [2.0, 1.5, 1.25, 1.0, 0.875, 0.85];
const COMPACT_HEADING_SCALES: [f32; 6] = [1.7, 1.4, 1.2, 1.05, 1.0, 0.95];
/// GitHub's line height for body text, headings, and code blocks.
const DOCUMENT_LINE_HEIGHT: f32 = 1.5;
const DOCUMENT_HEADING_LINE_HEIGHT: f32 = 1.25;
const DOCUMENT_CODE_LINE_HEIGHT: f32 = 1.45;
/// GitHub draws code at 85% of the body size.
const DOCUMENT_CODE_SCALE: f32 = 0.85;

impl MarkdownViewStyle {
    fn document(self) -> bool {
        self.layout == MarkdownLayout::Document
    }

    /// Line height in points for text of `size`, or `None` for the font's own.
    fn line_height(self, size: f32) -> Option<f32> {
        self.document().then_some(size * DOCUMENT_LINE_HEIGHT)
    }

    /// Size of code relative to the text around it.
    fn code_scale(self) -> f32 {
        if self.document() {
            DOCUMENT_CODE_SCALE
        } else {
            0.95
        }
    }
}

/// Where the drawn tables landed, in document order.
#[derive(Default)]
pub(super) struct MarkdownViewOutput {
    /// Each table's starting byte offset in the parsed text and where it was drawn.
    pub(super) table_rects: Vec<(usize, Rect)>,
    /// Each top-level heading's block index and where it was drawn.
    pub(super) heading_rects: Vec<(usize, Rect)>,
}

/// Opaque fills mixed from the panel and text colours. Help is its own window with nothing
/// drawn beneath, where a translucent fill such as `faint_bg_color` would look black.
fn tint(ui: &egui::Ui, amount: f32) -> Color32 {
    let visuals = ui.visuals();
    visuals
        .panel_fill
        .lerp_to_gamma(visuals.text_color(), amount)
}

/// Draws parsed Markdown blocks top to bottom at the available width.
pub(super) fn show_markdown(
    ui: &mut egui::Ui,
    blocks: &[Block],
    style: MarkdownViewStyle,
) -> MarkdownViewOutput {
    let mut output = MarkdownViewOutput::default();
    let size = style.body_size;
    ui.spacing_mut().item_spacing.y = if style.document() { size } else { size * 0.5 };
    // Table rows and list markers follow the text size, not the size of buttons.
    ui.spacing_mut().interact_size.y = style.line_height(size).unwrap_or(size * 1.3);
    for (index, block) in blocks.iter().enumerate() {
        // GitHub sets headings apart with extra room above, except at the very top.
        if style.document() && index > 0 && matches!(block, Block::Heading(..)) {
            ui.add_space(size * 0.5);
        }
        let top = ui.cursor().top();
        show_block(ui, block, style, &mut output, index);
        if matches!(block, Block::Heading(..)) {
            let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top());
            output.heading_rects.push((index, rect));
        }
    }
    output
}

// Draw one block and record table positions.
fn show_block(
    ui: &mut egui::Ui,
    block: &Block,
    style: MarkdownViewStyle,
    output: &mut MarkdownViewOutput,
    index: usize,
) {
    let size = style.body_size;
    match block {
        Block::Heading(level, inline) => show_heading(ui, *level, inline, style),
        Block::Paragraph(inline) => {
            let mut job = inline_job(ui, inline, size, false, style, style.line_height(size));
            job.wrap.max_width = ui.available_width();
            ui.add(egui::Label::new(job).wrap());
        }
        Block::List { start, items } => {
            ui.scope(|ui| {
                // GitHub keeps list items closer together than paragraphs.
                if style.document() {
                    ui.spacing_mut().item_spacing.y = size * 0.25;
                }
                for (number, item) in items.iter().enumerate() {
                    let marker = match start {
                        Some(first) => format!("{}.", first + number as u64),
                        None => "•".to_owned(),
                    };
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = size * 0.4;
                        let marker_width = size * 1.4;
                        ui.add_sized(
                            [marker_width, ui.spacing().interact_size.y],
                            egui::Label::new(
                                egui::RichText::new(marker)
                                    .size(size)
                                    .family(style.fonts.text(false)),
                            ),
                        );
                        ui.vertical(|ui| {
                            for (inner, block) in item.iter().enumerate() {
                                show_block(ui, block, style, output, index * 1000 + inner);
                            }
                        });
                    });
                }
            });
        }
        Block::Code(text) => show_code_block(ui, text, style),
        Block::Quote(blocks) => show_quote(ui, blocks, style, output, index),
        Block::Table {
            source_start, rows, ..
        } if style.table_placeholders => {
            // The box grows with the row count up to a few rows, so tables keep their shape.
            let height = size * 1.4 * rows.len().clamp(2, 8) as f32;
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
            output.table_rects.push((*source_start, rect));
        }
        Block::Table {
            source_start,
            alignments,
            rows,
        } => {
            let rect = show_table(ui, alignments, rows, style, index);
            output.table_rects.push((*source_start, rect));
        }
        Block::Rule if style.document() => {
            // GitHub draws a thick bar with extra room on both sides.
            ui.add_space(size * 0.5);
            let (rect, _) = ui
                .allocate_exact_size(Vec2::new(ui.available_width(), size * 0.25), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, tint(ui, 0.15));
            ui.add_space(size * 0.5);
        }
        Block::Rule => {
            ui.separator();
        }
    }
}

/// Draws a heading. In the document layout levels 1 and 2 get a rule a little below them.
fn show_heading(ui: &mut egui::Ui, level: u8, inline: &Inline, style: MarkdownViewStyle) {
    let size = style.body_size;
    let level_index = usize::from(level.saturating_sub(1)).min(5);
    if !style.document() {
        ui.add_space(size * 0.4);
        let mut job = inline_job(
            ui,
            inline,
            size * COMPACT_HEADING_SCALES[level_index],
            true,
            style,
            None,
        );
        job.wrap.max_width = ui.available_width();
        ui.add(egui::Label::new(job).wrap());
        if level <= 2 {
            ui.separator();
        }
        return;
    }
    let heading_size = size * DOCUMENT_HEADING_SCALES[level_index];
    let mut job = inline_job(
        ui,
        inline,
        heading_size,
        true,
        style,
        Some(heading_size * DOCUMENT_HEADING_LINE_HEIGHT),
    );
    job.wrap.max_width = ui.available_width();
    if level > 2 {
        ui.add(egui::Label::new(job).wrap());
        return;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add(egui::Label::new(job).wrap());
        ui.add_space(heading_size * 0.3);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, tint(ui, 0.15));
    });
}

/// Draws a fenced or indented code block on a tinted, padded box.
fn show_code_block(ui: &mut egui::Ui, text: &str, style: MarkdownViewStyle) {
    let size = style.body_size;
    let document = style.document();
    let (fill, margin, radius) = if document {
        (tint(ui, 0.05), size, 6)
    } else {
        (ui.visuals().faint_bg_color, size * 0.5, 4)
    };
    let code_size = size * style.code_scale();
    egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin::same(margin as i8))
        .corner_radius(radius)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut job = egui::text::LayoutJob::single_section(
                text.to_owned(),
                egui::TextFormat {
                    font_id: FontId::new(code_size, style.fonts.mono(false)),
                    color: ui.visuals().text_color(),
                    line_height: document.then_some(code_size * DOCUMENT_CODE_LINE_HEIGHT),
                    ..Default::default()
                },
            );
            job.wrap.max_width = ui.available_width();
            ui.add(egui::Label::new(job).wrap());
        });
}

/// Draws a block quote with a bar on its left. The document layout dims its text as
/// GitHub does.
fn show_quote(
    ui: &mut egui::Ui,
    blocks: &[Block],
    style: MarkdownViewStyle,
    output: &mut MarkdownViewOutput,
    index: usize,
) {
    let size = style.body_size;
    let (indent, bar_width, bar_color) = if style.document() {
        (size, size * 0.25, tint(ui, 0.2))
    } else {
        (size * 0.8, 2.0, ui.visuals().weak_text_color())
    };
    egui::Frame::new()
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin {
            left: (indent + bar_width) as i8,
            ..egui::Margin::ZERO
        })
        .show(ui, |ui| {
            if style.document() {
                ui.visuals_mut().override_text_color = Some(ui.visuals().weak_text_color());
            }
            let top = ui.cursor().top();
            for (inner, block) in blocks.iter().enumerate() {
                show_block(ui, block, style, output, index * 1000 + inner);
            }
            let bar = Rect::from_x_y_ranges(
                (ui.min_rect().left() - indent - bar_width)..=(ui.min_rect().left() - indent),
                top..=ui.min_rect().bottom(),
            );
            ui.painter().rect_filled(bar, 0.0, bar_color);
        });
}

// Lay out inline runs with their marks at one text size and, when given, one line height.
fn inline_job(
    ui: &egui::Ui,
    inline: &Inline,
    size: f32,
    bold: bool,
    style: MarkdownViewStyle,
    line_height: Option<f32>,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let text_color = ui.visuals().text_color();
    // GitHub's code chip is a clearly tinted box; the compact layout keeps a faint one.
    let code_fill = if style.document() {
        tint(ui, 0.12)
    } else {
        ui.visuals().faint_bg_color
    };
    for span in inline {
        let family = if span.code {
            style.fonts.mono(bold || span.bold)
        } else {
            style.fonts.text(bold || span.bold)
        };
        let color = if span.link {
            ui.visuals().hyperlink_color
        } else {
            text_color
        };
        let mut format = egui::TextFormat {
            font_id: FontId::new(
                if span.code {
                    size * style.code_scale()
                } else {
                    size
                },
                family,
            ),
            color,
            italics: span.italic,
            line_height,
            ..Default::default()
        };
        if span.code {
            format.background = code_fill;
        }
        if span.strike {
            format.strikethrough = Stroke::new(1.0, color);
        }
        if span.link {
            format.underline = Stroke::new(1.0, color);
        }
        // egui pads no text background, so thin spaces give the code chip its side padding.
        let padded = span.code && style.document();
        if padded {
            job.append("\u{2009}", 0.0, format.clone());
        }
        job.append(&span.text, 0.0, format.clone());
        if padded {
            job.append("\u{2009}", 0.0, format);
        }
    }
    job
}
