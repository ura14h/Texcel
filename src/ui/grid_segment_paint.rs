use super::*;

#[cfg(test)]
#[path = "grid_segment_paint_test.rs"]
mod tests;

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
/// `clip` already reaches over the row and column headers where the pane meets them.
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
        for band in selection_frame_bands(rect, selected_edges, painter.pixels_per_point()) {
            painter.rect_filled(band, 0.0, palette.selection);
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

/// The fill handle's side in points at 100% sheet zoom.
pub(in crate::ui) const FILL_HANDLE_SIZE: f32 = 8.0;

/// The selection frame's width in points, before rounding to whole device pixels.
const SELECTION_FRAME_WIDTH: f32 = 2.0;

/// How far the selection frame reaches past the cell edge, so its clip can cover it.
pub(in crate::ui) const SELECTION_FRAME_REACH: f32 = 2.0;

/// Returns the filled bands of the selection frame along the selected edges of one segment.
/// Each band is centered on the cell boundary, as Excel draws it, and snapped to whole device
/// pixels so every side has the same width at any display scale.
pub(in crate::ui) fn selection_frame_bands(
    rect: Rect,
    [top, bottom, left, right]: [bool; 4],
    pixels_per_point: f32,
) -> Vec<Rect> {
    let width = (SELECTION_FRAME_WIDTH * pixels_per_point).round().max(2.0);
    let before = (width / 2.0).floor();
    // The device-pixel boundary nearest to a cell edge, shared by neighbouring segments.
    let snap = |value: f32| (value * pixels_per_point).round();
    let band = |value: f32| {
        let start = snap(value) - before;
        (start / pixels_per_point, (start + width) / pixels_per_point)
    };
    let x_start = if left {
        band(rect.left()).0
    } else {
        snap(rect.left()) / pixels_per_point
    };
    let x_end = if right {
        band(rect.right()).1
    } else {
        snap(rect.right()) / pixels_per_point
    };
    let y_start = if top {
        band(rect.top()).0
    } else {
        snap(rect.top()) / pixels_per_point
    };
    let y_end = if bottom {
        band(rect.bottom()).1
    } else {
        snap(rect.bottom()) / pixels_per_point
    };
    let mut bands = Vec::new();
    for (selected, edge) in [(top, rect.top()), (bottom, rect.bottom())] {
        if selected {
            let (start, end) = band(edge);
            bands.push(Rect::from_x_y_ranges(x_start..=x_end, start..=end));
        }
    }
    for (selected, edge) in [(left, rect.left()), (right, rect.right())] {
        if selected {
            let (start, end) = band(edge);
            bands.push(Rect::from_x_y_ranges(start..=end, y_start..=y_end));
        }
    }
    bands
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
