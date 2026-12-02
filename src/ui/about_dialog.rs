use super::*;

/// The copyright line shown with the app name and version.
pub(crate) const APP_COPYRIGHT: &str = "© 2026 Hiroki Ishiura";

/// The app icon's side in the About dialog.
const ABOUT_ICON_SIZE: f32 = 64.0;
/// The About dialog's content width: room for the icon, the copyright line, and margins.
const ABOUT_CONTENT_WIDTH: f32 = 280.0;

impl TexcelApp {
    /// Shows the app icon left of the app name, version, and copyright in a small dialog.
    pub(super) fn draw_about_dialog(&mut self, ctx: &egui::Context) {
        if !self.about_dialog_open {
            return;
        }
        let language = self.language;
        let mut close = false;
        let modal_id = Id::unique("texcel_about");
        let close_key = self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Escape, false)
            || self.dialog_key_pressed_in_modal(ctx, modal_id, Key::Enter, false);
        let icon = about_icon(ctx);
        egui::Modal::new(modal_id).show(ctx, |ui| {
            // A fixed width keeps the dialog as narrow as its content needs.
            ui.set_width(ABOUT_CONTENT_WIDTH);
            visual::dialog_surface(ui, |ui| {
                visual::prepare_dialog_body(ui);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = visual::SPACE_16;
                    if let Some(icon) = &icon {
                        ui.add(
                            egui::Image::new(icon)
                                .fit_to_exact_size(Vec2::splat(ABOUT_ICON_SIZE))
                                .alt_text("Texcel"),
                        );
                    }
                    ui.vertical(|ui| {
                        visual::dialog_title(ui, "Texcel");
                        ui.label(
                            Message::new("about-version")
                                .with_text("version", env!("CARGO_PKG_VERSION"))
                                .resolve(language),
                        );
                        visual::caption(ui, APP_COPYRIGHT);
                    });
                });
                visual::group_gap(ui);
                ui.separator();
                let responses = visual::dialog_actions(
                    ui,
                    112.0,
                    &[visual::DialogAction::cancel(text(language, "action-close"))],
                );
                close |= responses[0].clicked();
            });
        });
        if close || close_key {
            self.about_dialog_open = false;
        }
    }
}

/// The app icon as a texture, decoded from the bundled artwork once and kept by egui.
/// `None` only if the bundled image cannot be read.
fn about_icon(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = Id::unique("texcel_about_icon");
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return Some(texture);
    }
    let bytes = include_bytes!("../../assets/icons/app_icon_linux_256.png");
    let image = image::load_from_memory(bytes).ok()?.into_rgba8();
    // Twice the shown size stays sharp on high-density displays.
    let side = (ABOUT_ICON_SIZE * 2.0) as u32;
    let image = image::imageops::resize(&image, side, side, image::imageops::FilterType::Lanczos3);
    let color =
        egui::ColorImage::from_rgba_unmultiplied([side as usize, side as usize], image.as_raw());
    let texture = ctx.load_texture("texcel-about-icon", color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}
