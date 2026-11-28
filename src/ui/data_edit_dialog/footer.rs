use crate::ui::{visual, *};

pub(super) enum DataEditFooterAction {
    Apply,
    Preview,
    Close,
    None,
}

/// Draws the platform-ordered actions and reports the one the user selected.
pub(super) fn draw_data_edit_footer(
    ui: &mut egui::Ui,
    language: crate::i18n::Language,
    pending: bool,
    options_unchanged: bool,
    preview_ready: bool,
) -> DataEditFooterAction {
    let can_apply = !pending && options_unchanged && preview_ready;
    // Applying is the default action; until a current preview is ready, making one is the
    // action shown as ready instead.
    let responses = visual::dialog_actions(
        ui,
        132.0,
        &[
            visual::DialogAction::default_action(text(language, "action-apply-diff"), can_apply),
            visual::DialogAction::other(text(language, "dialog-data-create-preview"), !pending)
                .emphasized(!can_apply),
            visual::DialogAction::cancel(text(language, "action-close")),
        ],
    );
    match responses.iter().position(egui::Response::clicked) {
        Some(0) => DataEditFooterAction::Apply,
        Some(1) => DataEditFooterAction::Preview,
        Some(2) => DataEditFooterAction::Close,
        _ => DataEditFooterAction::None,
    }
}
