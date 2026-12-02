use super::egui::{Rect, pos2};
use super::selection_frame_bands;

#[test]
// Every side of the frame is equally wide in device pixels and lies on whole pixels, even when
// the cell edges fall between pixels at 125% or 150% display scaling.
fn selection_frame_sides_are_equally_wide_on_whole_pixels() {
    for pixels_per_point in [1.0, 1.25, 1.5, 2.0] {
        let cell = Rect::from_min_max(pos2(40.3, 21.7), pos2(112.9, 43.1));
        let bands = selection_frame_bands(cell, [true; 4], pixels_per_point);
        assert_eq!(bands.len(), 4);
        let thickness = |band: &Rect| band.width().min(band.height()) * pixels_per_point;
        let expected = thickness(&bands[0]);
        assert!(expected >= 2.0, "{pixels_per_point}: {expected}");
        for band in &bands {
            assert!(
                (thickness(band) - expected).abs() < 1e-3,
                "{pixels_per_point}: {bands:?}"
            );
            for value in [band.min.x, band.min.y, band.max.x, band.max.y] {
                let device = value * pixels_per_point;
                assert!(
                    (device - device.round()).abs() < 1e-3,
                    "{pixels_per_point}: {band:?}"
                );
            }
        }
        // Centered on the cell edge: the top band covers the edge from both sides.
        assert!(bands[0].min.y < cell.top() && bands[0].max.y > cell.top());
    }
}

#[test]
// Two cells side by side in one selection share the boundary pixel, so the frame across them
// has no light seam where one segment ends and the next begins.
fn neighbouring_segments_meet_on_the_same_pixel() {
    let pixels_per_point = 1.25;
    let left = Rect::from_min_max(pos2(10.0, 10.0), pos2(57.3, 30.0));
    let right = Rect::from_min_max(pos2(57.3, 10.0), pos2(99.1, 30.0));
    let left_top = selection_frame_bands(left, [true, false, true, false], pixels_per_point)[0];
    let right_top = selection_frame_bands(right, [true, false, false, true], pixels_per_point)[0];
    assert_eq!(left_top.max.x, right_top.min.x);
}
