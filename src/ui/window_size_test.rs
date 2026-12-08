use super::*;

#[test]
// The first window keeps the usual size on a screen with room for it, shrinks to a smaller
// screen, and never goes below the minimum size.
fn the_first_window_fits_the_screen() {
    let usual = [1120.0, 760.0];
    let min = [760.0, 500.0];
    assert_eq!(fit_window_size(usual, min, [1800.0, 1000.0]), usual);
    // A 1440×900 screen with a 48-point taskbar, less the frame, title and menu bars.
    assert_eq!(
        fit_window_size(usual, min, [1424.0, 773.0]),
        [1120.0, 760.0]
    );
    assert_eq!(
        fit_window_size(usual, min, [1350.0, 700.0]),
        [1120.0, 700.0]
    );
    assert_eq!(fit_window_size(usual, min, [600.0, 400.0]), min);
}
