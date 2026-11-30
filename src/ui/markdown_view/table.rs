//! Draws a Markdown table: columns as wide as their content, wrapped when the table would not
//! fit, and in the document layout with GitHub's cell borders, padding, and row tint.

use super::*;

/// Draws one table with each column as wide as its widest cell, aligned as the separator
/// row says, and wraps the widest columns when the table would not fit. The document
/// layout pads every cell, draws its border, and tints every second body row as GitHub does.
pub(super) fn show_table(
    ui: &mut egui::Ui,
    alignments: &[pulldown_cmark::Alignment],
    rows: &[Vec<Inline>],
    style: MarkdownViewStyle,
    index: usize,
) -> Rect {
    let size = style.body_size;
    let document = style.document();
    let line_height = style.line_height(size);
    let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut natural = vec![0.0_f32; columns];
    for (row_index, row) in rows.iter().enumerate() {
        for (column, cell) in row.iter().enumerate() {
            let mut job = inline_job(ui, cell, size, row_index == 0, style, line_height);
            job.wrap.max_width = f32::INFINITY;
            let width = ui.painter().layout_job(job).size().x;
            natural[column] = natural[column].max(width);
        }
    }
    // Many columns shrink the gaps too, so even a very wide table stays in view. In the
    // document layout the gap is the cell padding on both sides, with no frame around it.
    let (frame, wanted_gap) = if document {
        (1.0, size * 1.6)
    } else {
        (size * 0.6 + 1.0, size)
    };
    let gap = wanted_gap.min((ui.available_width() - frame).max(0.0) / (columns as f32 * 2.0));
    let separating_gaps = if document {
        columns as f32
    } else {
        columns as f32 - 1.0
    };
    let room = ui.available_width() - gap * separating_gaps - frame;
    let widths = fit_column_widths(&natural, room, gap);
    let aligns = (0..columns)
        .map(|column| match alignments.get(column) {
            Some(pulldown_cmark::Alignment::Center) => egui::Align::Center,
            Some(pulldown_cmark::Alignment::Right) => egui::Align::RIGHT,
            _ => egui::Align::LEFT,
        })
        .collect::<Vec<_>>();
    // Wrap each cell at its column width, then size each column to its widest cell.
    let galleys = rows
        .iter()
        .enumerate()
        .map(|(row_index, row)| {
            row.iter()
                .enumerate()
                .map(|(column, cell)| {
                    let mut job = inline_job(ui, cell, size, row_index == 0, style, line_height);
                    job.wrap.max_width = widths[column];
                    job.halign = aligns[column];
                    ui.painter().layout_job(job)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut column_widths = vec![0.0_f32; columns];
    for row in &galleys {
        for (column, galley) in row.iter().enumerate() {
            // A glyph wider than a very narrow column is clipped instead of widening it.
            column_widths[column] = column_widths[column]
                .max(galley.size().x)
                .min(widths[column]);
        }
    }
    let padding = if document {
        Vec2::new(gap / 2.0, size * 0.375)
    } else {
        Vec2::ZERO
    };
    let text_color = ui.visuals().text_color();
    let border = Stroke::new(
        if document { 1.0 } else { 0.5 },
        ui.visuals().widgets.noninteractive.bg_stroke.color,
    );
    let stripe = tint(ui, 0.04);
    egui::Frame::new()
        .stroke(if document { Stroke::NONE } else { border })
        .inner_margin(egui::Margin::same(if document {
            0
        } else {
            (size * 0.3) as i8
        }))
        .show(ui, |ui| {
            egui::Grid::new(("texcel_markdown_table", index))
                .striped(!document)
                .min_col_width(0.0)
                .spacing(if document {
                    Vec2::ZERO
                } else {
                    Vec2::new(gap, size * 0.3)
                })
                .show(ui, |ui| {
                    for (row_index, row) in galleys.into_iter().enumerate() {
                        let row_height =
                            row.iter().map(|galley| galley.size().y).fold(0.0, f32::max);
                        for (column, galley) in row.into_iter().enumerate() {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(column_widths[column], row_height) + padding * 2.0,
                                Sense::hover(),
                            );
                            let text = galley.text().to_owned();
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Label, true, &text)
                            });
                            if document {
                                if row_index > 0 && row_index % 2 == 0 {
                                    ui.painter().rect_filled(rect, 0.0, stripe);
                                }
                                ui.painter().rect_stroke(
                                    rect,
                                    0.0,
                                    border,
                                    egui::StrokeKind::Middle,
                                );
                            }
                            let inner = rect.shrink2(padding);
                            // A right- or center-aligned galley is drawn from that edge.
                            let anchor = match aligns[column] {
                                egui::Align::Center => inner.center_top(),
                                egui::Align::Max => inner.right_top(),
                                egui::Align::Min => inner.left_top(),
                            };
                            ui.painter()
                                .with_clip_rect(inner.intersect(ui.clip_rect()))
                                .galley(anchor, galley, text_color);
                        }
                        ui.end_row();
                    }
                });
        })
        .response
        .rect
}

/// Gives narrow columns their natural width and splits the remaining room evenly among
/// the wider ones, never below `minimum`.
pub(super) fn fit_column_widths(natural: &[f32], room: f32, minimum: f32) -> Vec<f32> {
    let mut order = (0..natural.len()).collect::<Vec<_>>();
    order.sort_by(|left, right| natural[*left].total_cmp(&natural[*right]));
    let mut widths = vec![0.0; natural.len()];
    let mut remaining = room.max(0.0);
    for (placed, column) in order.iter().enumerate() {
        let share = remaining / (natural.len() - placed) as f32;
        let width = natural[*column].min(share).max(minimum);
        widths[*column] = width;
        remaining -= width;
    }
    widths
}
