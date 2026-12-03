use super::*;

/// A cell area from (40, 30) to (400, 300) with two frozen rows and one frozen column.
fn bounds() -> EdgeFadeBounds {
    EdgeFadeBounds {
        left: 40.0,
        top: 30.0,
        right: 400.0,
        bottom: 300.0,
        frozen_x: 120.0,
        frozen_y: 90.0,
    }
}

#[test]
// The bottom and right fades always show, one row high and one and a half ellipses wide;
// the top and left fades show once cells have scrolled out there, past the frozen panes.
fn fades_sit_at_the_scrolling_edges() {
    let [top, bottom, left, right] = edge_fade_rects(bounds(), 26.0, 12.0, false, false);
    assert!(
        !top.3 && !left.3,
        "nothing has scrolled out at the top or left"
    );
    assert_eq!(
        (bottom.0, bottom.1),
        (Pos2::new(40.0, 274.0), Pos2::new(400.0, 300.0))
    );
    assert_eq!(bottom.2, egui::Direction::BottomUp);
    assert!(bottom.3);
    assert_eq!(
        (right.0, right.1),
        (Pos2::new(388.0, 30.0), Pos2::new(400.0, 300.0))
    );
    assert_eq!(right.2, egui::Direction::RightToLeft);
    assert!(right.3);

    let [top, _, left, _] = edge_fade_rects(bounds(), 26.0, 12.0, true, true);
    // The top fade begins under the frozen rows and spans the frozen column, which scrolls
    // up and down; the left fade begins past the frozen column and spans the frozen rows.
    assert_eq!(
        (top.0, top.1),
        (Pos2::new(40.0, 90.0), Pos2::new(400.0, 116.0))
    );
    assert_eq!(top.2, egui::Direction::TopDown);
    assert!(top.3);
    assert_eq!(
        (left.0, left.1),
        (Pos2::new(120.0, 30.0), Pos2::new(132.0, 300.0))
    );
    assert_eq!(left.2, egui::Direction::LeftToRight);
    assert!(left.3);
}

#[test]
// A fade never reaches into the frozen panes or past the cell area when the area is small.
fn fades_stay_inside_the_scrolling_area() {
    let small = EdgeFadeBounds {
        bottom: 100.0,
        right: 125.0,
        ..bounds()
    };
    let [top, bottom, left, right] = edge_fade_rects(small, 26.0, 12.0, true, true);
    assert_eq!(top.1.y, 100.0);
    assert_eq!(bottom.0.y, 90.0);
    assert_eq!(left.1.x, 125.0);
    assert_eq!(right.0.x, 120.0);
}
