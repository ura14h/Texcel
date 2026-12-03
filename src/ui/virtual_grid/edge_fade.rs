use super::*;

#[cfg(test)]
#[path = "edge_fade_test.rs"]
mod tests;

/// How much of the sheet's background covers the cells at the very edge of a fade; the
/// cover thins to nothing across the fade.
const EDGE_FADE_STRENGTH: f32 = 0.5;

/// The fade's width at the left and right edges, in ellipsis characters of the sheet font.
const SIDE_FADE_ELLIPSES: f32 = 1.5;

impl GridViewportFrame<'_> {
    /// Fades the cells where they scroll out of view: at the bottom and right edges, where
    /// the sheet always continues, and at the top and left once cells have scrolled out
    /// there. The top and left fades start past the frozen rows and columns, which do not
    /// scroll that way. Headers are not faded. Top and bottom fades are one row high; left
    /// and right fades are one and a half ellipses wide.
    pub(super) fn draw_edge_fades(&self, grid_ui: &egui::Ui, painter: &egui::Painter) {
        let row = self.row_layout.base_height();
        let font = FontId::new(
            GRID_TEXT_SIZE * self.grid.layout.scale(),
            grid_font_family(false),
        );
        let side = grid_ui.fonts_mut(|fonts| fonts.glyph_width(&font, '…')) * SIDE_FADE_ELLIPSES;
        let edge = self.palette.background.gamma_multiply(EDGE_FADE_STRENGTH);
        let (left, top) = (self.body_min.x, self.body_min.y);
        let (right, bottom) = (self.viewport_rect.max.x, self.viewport_rect.max.y);
        let fade = |min: Pos2, max: Pos2, direction: egui::Direction| {
            let rect = Rect::from_min_max(min, max);
            if rect.is_positive() {
                painter.add(egui::Shape::gradient_rect(
                    rect,
                    direction,
                    [edge, Color32::TRANSPARENT],
                ));
            }
        };
        for (min, max, direction, shown) in edge_fade_rects(
            EdgeFadeBounds {
                left,
                top,
                right,
                bottom,
                frozen_x: self.frozen_x,
                frozen_y: self.frozen_y,
            },
            row,
            side,
            self.effective_scroll_x > 0.0,
            self.effective_scroll_y > 0.0,
        ) {
            if shown {
                fade(min, max, direction);
            }
        }
    }
}

/// The cell area's edges and where its scrolling part starts past the frozen panes.
#[derive(Clone, Copy)]
pub(super) struct EdgeFadeBounds {
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) right: f32,
    pub(super) bottom: f32,
    pub(super) frozen_x: f32,
    pub(super) frozen_y: f32,
}

/// The four fades as corners, the direction they thin out in, and whether each is shown:
/// top, bottom, left, right.
pub(super) fn edge_fade_rects(
    bounds: EdgeFadeBounds,
    row: f32,
    side: f32,
    scrolled_right: bool,
    scrolled_down: bool,
) -> [(Pos2, Pos2, egui::Direction, bool); 4] {
    let EdgeFadeBounds {
        left,
        top,
        right,
        bottom,
        frozen_x,
        frozen_y,
    } = bounds;
    [
        // Rows scrolled up out of view go under the column letters or the frozen rows.
        (
            Pos2::new(left, frozen_y),
            Pos2::new(right, (frozen_y + row).min(bottom)),
            egui::Direction::TopDown,
            scrolled_down,
        ),
        (
            Pos2::new(left, (bottom - row).max(frozen_y)),
            Pos2::new(right, bottom),
            egui::Direction::BottomUp,
            true,
        ),
        // Columns scrolled left out of view go under the row numbers or the frozen columns.
        (
            Pos2::new(frozen_x, top),
            Pos2::new((frozen_x + side).min(right), bottom),
            egui::Direction::LeftToRight,
            scrolled_right,
        ),
        (
            Pos2::new((right - side).max(frozen_x), top),
            Pos2::new(right, bottom),
            egui::Direction::RightToLeft,
            true,
        ),
    ]
}
