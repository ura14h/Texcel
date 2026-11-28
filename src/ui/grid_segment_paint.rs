use super::*;

/// Paints one cell's fill and boundary behind its text.
pub(super) fn paint_cell_base(
    painter: &egui::Painter,
    rect: Rect,
    row: usize,
    selected: bool,
    active: bool,
    palette: &GridThemePalette,
) -> Color32 {
    let fill = if row == 0 {
        palette.header_background
    } else {
        palette.background
    };
    painter.rect_filled(rect, 0.0, fill);
    if selected && !active {
        painter.rect_filled(rect, 0.0, palette.selection_fill);
    }
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(0.7, palette.grid),
        egui::StrokeKind::Inside,
    );
    fill
}

/// One cell segment's share of the selection outline and fill handle, painted after every
/// cell. Both reach a little past the cell, so a neighbouring cell painted later would cover
/// that part, by one pixel on rows whose edge falls between two device pixels.
#[derive(Clone, Copy)]
pub(in crate::ui) struct SelectionOverlay {
    /// The pane the segment is clipped to.
    pub(in crate::ui) clip: Rect,
    pub(in crate::ui) rect: Rect,
    pub(in crate::ui) selected_edges: [bool; 4],
    pub(in crate::ui) fill_handle: Option<Rect>,
}

/// Paints the selection outline and its small fill handle over one cell segment.
/// The outline edges may belong to a fill-handle preview that extends past the selection.
pub(in crate::ui) fn paint_selection_overlay(
    painter: &egui::Painter,
    overlay: SelectionOverlay,
    palette: &GridThemePalette,
) {
    let SelectionOverlay {
        clip,
        rect,
        selected_edges,
        fill_handle,
    } = overlay;
    let painter = painter.with_clip_rect(clip);
    if selected_edges.contains(&true) {
        let rect = rect.shrink(0.75);
        let stroke = Stroke::new(2.0, palette.selection);
        let [top, bottom, left, right] = selected_edges;
        if top {
            painter.line_segment([rect.left_top(), rect.right_top()], stroke);
        }
        if bottom {
            painter.line_segment([rect.left_bottom(), rect.right_bottom()], stroke);
        }
        if left {
            painter.line_segment([rect.left_top(), rect.left_bottom()], stroke);
        }
        if right {
            painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
        }
    }
    if let Some(handle) = fill_handle {
        painter.rect_filled(handle, 1.0, palette.selection);
        painter.rect_stroke(
            handle,
            1.0,
            Stroke::new(1.0, palette.header_background),
            egui::StrokeKind::Inside,
        );
    }
}

/// Paints the dashed outline of copied or cut ranges over one cell segment.
/// A cut uses longer dashes so that it reads differently from a copy.
pub(super) fn paint_copy_marquee(
    painter: &egui::Painter,
    rect: Rect,
    address: CellAddress,
    marquee: Option<super::clipboard::CopyMarquee<'_>>,
    palette: &GridThemePalette,
) {
    let Some(marquee) = marquee else {
        return;
    };
    let (dash, gap) = if marquee.cut { (7.0, 3.0) } else { (3.0, 3.0) };
    let stroke = Stroke::new(1.5, palette.selection);
    // Inset from the cell edge so the outline stays visible inside the selection frame.
    const INSET: f32 = 3.5;
    for range in marquee.ranges {
        let (start, end) = range.normalized();
        if address.row < start.row
            || address.row > end.row
            || address.column < start.column
            || address.column > end.column
        {
            continue;
        }
        let left = rect.left()
            + if address.column == start.column {
                INSET
            } else {
                0.0
            };
        let right = rect.right()
            - if address.column == end.column {
                INSET
            } else {
                0.0
            };
        let top = rect.top() + if address.row == start.row { INSET } else { 0.0 };
        let bottom = rect.bottom() - if address.row == end.row { INSET } else { 0.0 };
        let mut edges = Vec::new();
        if address.row == start.row {
            edges.push([egui::pos2(left, top), egui::pos2(right, top)]);
        }
        if address.row == end.row {
            edges.push([egui::pos2(left, bottom), egui::pos2(right, bottom)]);
        }
        if address.column == start.column {
            edges.push([egui::pos2(left, top), egui::pos2(left, bottom)]);
        }
        if address.column == end.column {
            edges.push([egui::pos2(right, top), egui::pos2(right, bottom)]);
        }
        for edge in edges {
            painter.extend(egui::Shape::dashed_line(&edge, stroke, dash, gap));
        }
    }
}
