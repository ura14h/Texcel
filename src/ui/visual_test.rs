use super::*;

/// What one frame of the action row produced: each button's left edge, the row's right end,
/// and the area the row was laid out in.
struct DrawnRow {
    lefts: Vec<f32>,
    right_end: f32,
    area: super::super::egui::Rect,
}

#[test]
/// Orders a dialog's actions by the platform rule: right-aligned, reading on Windows and Linux
/// default, others as given, Cancel; macOS mirrored; start actions at the left end.
fn dialog_actions_follow_the_platform_order() {
    let mut harness = egui_kittest::Harness::new_ui_state(
        |ui, row: &mut DrawnRow| {
            row.area = ui.max_rect();
            let responses = dialog_actions(
                ui,
                80.0,
                &[
                    DialogAction::cancel("Cancel".to_owned()),
                    DialogAction::other("Second".to_owned(), true),
                    DialogAction::start("Reset".to_owned()),
                    DialogAction::default_action("Do".to_owned(), true),
                    DialogAction::other("Third".to_owned(), true),
                ],
            );
            row.lefts = responses
                .iter()
                .map(|response| response.rect.left())
                .collect();
            row.right_end = responses
                .iter()
                .map(|response| response.rect.right())
                .fold(f32::MIN, f32::max);
        },
        DrawnRow {
            lefts: Vec::new(),
            right_end: 0.0,
            area: super::super::egui::Rect::NOTHING,
        },
    );
    harness.run();
    let row = harness.state();
    assert!(
        (row.right_end - row.area.right()).abs() <= 1.0,
        "right-aligned: {} in {:?}",
        row.right_end,
        row.area
    );
    let [cancel, second, reset, default, third] = row.lefts[..] else {
        panic!("five buttons")
    };
    if cfg!(target_os = "macos") {
        assert!(cancel < third && third < second && second < default);
    } else {
        assert!(default < second && second < third && third < cancel);
    }
    assert!(
        (reset - row.area.left()).abs() <= 1.0,
        "the start action sits at the left end"
    );
}
