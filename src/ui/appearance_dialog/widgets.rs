use super::*;

/// Gives each page a clear title and a short explanation of its scope.
pub(super) fn settings_page_header(ui: &mut egui::Ui, title: &str, description: &str) {
    visual::page_title(ui, title);
    visual::caption(ui, description);
    ui.add_space(visual::SPACE_4);
}

/// Names a setting group and leaves a short gap before its rows.
pub(super) fn settings_section(ui: &mut egui::Ui, title: &str) {
    visual::section_title(ui, title);
}

/// Aligns setting labels and lets controls define each row's real height.
pub(in crate::ui) fn settings_row(
    ui: &mut egui::Ui,
    label: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let available = ui.available_width();
    if available < 440.0 {
        stacked_row(ui, label, add_control);
        return;
    }
    let gap = 12.0_f32.min((available - 160.0).max(0.0));
    let label_width = 180.0_f32.min((available - gap - 1.0).max(1.0));
    let control_width = (available - label_width - gap).clamp(1.0, super::SETTINGS_CONTROL_WIDTH);
    side_by_side_row(ui, label, (label_width, gap, control_width), add_control);
}

/// Space between an option dialog's label column and its choices.
const OPTION_LABEL_GAP: f32 = 24.0;
/// The narrowest choices column; a narrower dialog puts each label above its choices.
const OPTION_MIN_CONTROL_WIDTH: f32 = 160.0;

/// The width of the widest of an option dialog's labels, so its label column is no wider
/// than the words in it.
pub(in crate::ui) fn option_label_width(ui: &egui::Ui, labels: &[String]) -> f32 {
    labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap(
                    label.clone(),
                    egui::FontId::proportional(visual::BODY_SIZE),
                    ui.visuals().text_color(),
                )
                .size()
                .x
        })
        .fold(0.0, f32::max)
        .ceil()
}

/// Lays out one row of Save As, Copy with Options, or Paste Special: the label in a column
/// `label_width` wide, from [`option_label_width`], and the choices right after it.
pub(in crate::ui) fn option_row(
    ui: &mut egui::Ui,
    label_width: f32,
    label: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let control_width = ui.available_width() - label_width - OPTION_LABEL_GAP;
    if control_width < OPTION_MIN_CONTROL_WIDTH {
        stacked_row(ui, label, add_control);
        return;
    }
    side_by_side_row(
        ui,
        label,
        (label_width, OPTION_LABEL_GAP, control_width),
        add_control,
    );
}

// Puts the label above its control when the row is too narrow for both side by side.
fn stacked_row(ui: &mut egui::Ui, label: &str, add_control: impl FnOnce(&mut egui::Ui)) {
    let color = ui.visuals().text_color();
    ui.vertical(|ui| {
        ui.add(settings_label(label, color));
        ui.scope(|ui| {
            ui.set_width(ui.available_width());
            configure_setting_control(ui);
            add_control(ui);
        });
    });
}

// Draws the label in its column, centred on the first control line, and the control beside
// it. The widths are the label column, the gap after it, and the control column.
fn side_by_side_row(
    ui: &mut egui::Ui,
    label: &str,
    (label_width, gap, control_width): (f32, f32, f32),
    add_control: impl FnOnce(&mut egui::Ui),
) {
    let color = ui.visuals().text_color();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let (label_rect, response) = ui.allocate_exact_size(
            egui::vec2(label_width, visual::BUTTON_HEIGHT),
            egui::Sense::hover(),
        );
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), label));
        ui.painter().text(
            label_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(visual::BODY_SIZE),
            color,
        );
        ui.allocate_ui_with_layout(
            egui::vec2(control_width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(control_width);
                ui.set_max_width(control_width);
                configure_setting_control(ui);
                add_control(ui);
            },
        );
    });
}

/// Height of one radio choice in a list, shorter than a button row.
const CHOICE_HEIGHT: f32 = 24.0;

/// Packs a list of radio choices closer together, keeping the first one level with its label.
pub(in crate::ui) fn compact_choices(ui: &mut egui::Ui) {
    ui.spacing_mut().interact_size.y = CHOICE_HEIGHT;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space((visual::BUTTON_HEIGHT - CHOICE_HEIGHT) / 2.0);
}

/// Builds a left-aligned settings label that may wrap at the available width.
fn settings_label(label: &str, color: Color32) -> egui::Label {
    egui::Label::new(egui::RichText::new(label).color(color))
        .halign(egui::Align::Min)
        .wrap()
}

/// Uses shared control spacing while allowing vertical content to grow naturally.
fn configure_setting_control(ui: &mut egui::Ui) {
    ui.spacing_mut().button_padding = Vec2::new(12.0, 6.0);
    ui.spacing_mut().interact_size.y = visual::BUTTON_HEIGHT;
    ui.spacing_mut().icon_spacing = visual::SPACE_8;
}

/// Shows the three theme choices as one compact segmented control.
pub(super) fn theme_selector(ui: &mut egui::Ui, theme: &mut ThemeChoice, language: Language) {
    let content_width = (control_width(ui) - 6.0).max(1.0);
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.set_min_width(content_width);
            ui.set_max_width(content_width);
            ui.spacing_mut().item_spacing.x = 1.0;
            ui.spacing_mut().button_padding.x = 4.0;
            let width = ((ui.available_width() - 2.0) / 3.0).max(0.0);
            ui.horizontal(|ui| {
                for (choice, label, help) in [
                    (
                        ThemeChoice::System,
                        text(language, "settings-theme-system"),
                        text(language, "settings-theme-system-help"),
                    ),
                    (
                        ThemeChoice::Light,
                        text(language, "settings-theme-light"),
                        text(language, "settings-theme-light-help"),
                    ),
                    (
                        ThemeChoice::Dark,
                        text(language, "settings-theme-dark"),
                        text(language, "settings-theme-dark-help"),
                    ),
                ] {
                    let response = ui.add_sized(
                        [width, CHROME_CONTROL_HEIGHT],
                        egui::Button::selectable(*theme == choice, label).corner_radius(5.0),
                    );
                    if response.clicked() {
                        *theme = choice;
                    }
                    response.on_hover_text(help);
                }
            });
        });
}

/// Keeps menu controls within the same short width as their setting rows.
pub(super) fn control_width(ui: &egui::Ui) -> f32 {
    ui.available_width().min(SETTINGS_CONTROL_WIDTH)
}
