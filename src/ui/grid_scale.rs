//! Sheet zoom for the grid: sizes are kept at 100% and multiplied only where the grid is drawn.
use super::*;

/// The smallest sheet zoom the user can choose.
pub(super) const MIN_SHEET_ZOOM: f32 = 0.10;
/// The largest sheet zoom the user can choose.
pub(super) const MAX_SHEET_ZOOM: f32 = 4.0;

/// A table layout seen at the sheet zoom.
///
/// Its pixel methods return zoomed sizes and shadow the layout's own; every other
/// method reaches the stored layout through `Deref`, so stored widths stay at 100%.
#[derive(Clone, Copy)]
pub(super) struct ScaledLayout<'a> {
    layout: &'a TableLayout,
    scale: f32,
    /// Width of one half-width character of the grid monospace font at 100%.
    character_width: f64,
}

impl<'a> ScaledLayout<'a> {
    /// Views a stored layout at one grid scale, with sized columns measured in characters
    /// of `character_width`.
    pub(super) fn new(layout: &'a TableLayout, scale: f32, character_width: f64) -> Self {
        Self {
            layout,
            scale,
            character_width,
        }
    }

    /// Returns the width of one column width unit at 100%.
    pub(super) fn character_width(&self) -> f64 {
        self.character_width
    }

    /// Returns the factor applied to every grid size.
    pub(super) fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns one column's zoomed width in points.
    pub(super) fn column_width_pixels(&self, index: usize) -> f64 {
        self.layout
            .column_width_pixels_with(index, self.character_width)
            * f64::from(self.scale)
    }

    /// Returns the zoomed width of the columns before an index.
    pub(super) fn prefix_column_width_pixels(&self, columns: usize) -> f64 {
        self.layout
            .prefix_column_width_pixels_with(columns, self.character_width)
            * f64::from(self.scale)
    }
}

impl std::ops::Deref for ScaledLayout<'_> {
    type Target = TableLayout;

    fn deref(&self) -> &TableLayout {
        self.layout
    }
}

/// One window's sheet zoom, 1.0 for 100%; a new window starts at 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SheetZoom(pub(super) f32);

impl Default for SheetZoom {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Keeps a requested sheet zoom inside the supported range, in whole percent.
pub(super) fn clamp_sheet_zoom(zoom: f32) -> f32 {
    if !zoom.is_finite() {
        return 1.0;
    }
    ((zoom * 100.0).round() / 100.0).clamp(MIN_SHEET_ZOOM, MAX_SHEET_ZOOM)
}

/// Steps a sheet zoom to the next or previous multiple of 10%.
pub(super) fn step_sheet_zoom(zoom: f32, zoom_in: bool) -> f32 {
    let tens = (zoom * 10.0).round_ties_even();
    let tens = if (zoom * 10.0 - tens).abs() < 0.001 {
        if zoom_in { tens + 1.0 } else { tens - 1.0 }
    } else if zoom_in {
        (zoom * 10.0).ceil()
    } else {
        (zoom * 10.0).floor()
    };
    clamp_sheet_zoom(tens / 10.0)
}

/// This frame's zoom input over the sheet: Ctrl/Cmd+wheel turns and pinches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SheetZoomInput {
    /// Wheel notches turned with the zoom key held, positive away from the user. Scrolling
    /// that reports points, as trackpads do, counts one notch per line of scrolling.
    pub(super) notches: f32,
    /// The zoom factor of a pinch, 1.0 for none.
    pub(super) pinch: f32,
}

impl SheetZoomInput {
    /// Reads the zoom wheel notches and pinch factor from this frame's input. egui folds the
    /// zoom wheel into a smooth factor, so the notches are counted from the raw wheel events.
    pub(super) fn from_input(input: &egui::InputState, line_points: f32) -> Self {
        let zoom_key = egui::Modifiers::COMMAND;
        let mut notches = 0.0;
        let mut pinch = 1.0;
        for event in &input.events {
            match event {
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if modifiers.matches_any(zoom_key) => {
                    let turned = delta.x + delta.y;
                    notches += match unit {
                        egui::MouseWheelUnit::Point if line_points > 0.0 => turned / line_points,
                        egui::MouseWheelUnit::Point => 0.0,
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => turned,
                    };
                }
                egui::Event::Zoom(factor) => pinch *= factor,
                _ => {}
            }
        }
        // A touch screen pinch arrives as touches, which egui measures itself.
        if let Some(touch) = input.multi_touch() {
            pinch = touch.zoom_delta;
        }
        Self { notches, pinch }
    }

    /// Tells whether the input asks for any zoom change.
    pub(super) fn is_empty(&self) -> bool {
        self.notches == 0.0 && (self.pinch - 1.0).abs() <= f32::EPSILON
    }
}

/// Steps a sheet zoom 10% per whole wheel notch, as the zoom keys do. Part of a notch, from
/// a high-resolution wheel or a trackpad, is carried to the next turn in the same direction;
/// a turn the other way starts afresh. Returns the new zoom and the part carried on.
pub(super) fn step_sheet_zoom_by_notches(zoom: f32, carried: f32, turned: f32) -> (f32, f32) {
    let carried = if carried * turned < 0.0 { 0.0 } else { carried };
    let notches = carried + turned;
    if !notches.is_finite() {
        return (zoom, 0.0);
    }
    let whole = notches.trunc();
    // 39 steps cross the whole range, so more would only stop at a limit.
    let steps = whole.abs().min(40.0) as usize;
    let zoom = (0..steps).fold(zoom, |zoom, _| step_sheet_zoom(zoom, whole > 0.0));
    (zoom, notches - whole)
}

/// Height of the column-letter band at a grid scale.
pub(super) fn grid_header_height(scale: f32) -> f32 {
    HEADER_HEIGHT * scale
}

/// Size of header and grid text at a grid scale.
pub(super) fn grid_font_size(scale: f32) -> f32 {
    visual::BODY_SIZE * scale
}

#[cfg(test)]
#[path = "grid_scale_test.rs"]
mod tests;

/// Measures one half-width character of the grid monospace font at 100%, the column width
/// unit. Falls back to the bundled font's width before the grid fonts are installed.
pub(super) fn grid_character_width(ctx: &egui::Context) -> f64 {
    let family = grid_mono_font_family(false);
    let width = ctx.fonts_mut(|fonts| {
        if fonts.families().contains(&family) {
            fonts.glyph_width(&FontId::new(GRID_TEXT_SIZE, family), '0')
        } else {
            0.0
        }
    });
    if width > 0.0 {
        f64::from(width)
    } else {
        crate::document::REFERENCE_CHARACTER_WIDTH
    }
}

/// egui's scale for everything but the sheet: the OS standard UI text size over the 14-point
/// text roles. The UI has no size setting of its own.
pub(super) fn ui_zoom() -> f32 {
    crate::settings::font_points_to_logical(crate::settings::ui_font_points()) / visual::BODY_SIZE
}

/// The sheet's size before the UI scale is cancelled: the sheet text size over the 14-point
/// grid text, times the window's zoom.
pub(super) fn sheet_scale(sheet_font_points: f32, zoom: f32) -> f32 {
    crate::settings::font_points_to_logical(sheet_font_points) / visual::BODY_SIZE * zoom
}
