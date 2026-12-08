//! Holds the first document back until the OS fonts are installed. When the search outlasts
//! the short wait before the window opens, the root shows a one-line English message, drawn
//! with egui's own fonts because no Japanese-capable font is installed yet.

use super::*;

/// The startup message. It is English only: egui's built-in fonts cannot draw Japanese.
pub const STARTUP_MESSAGE: &str = "Starting Texcel…";
/// The root's size while it shows the startup message.
pub const STARTUP_WINDOW_SIZE: [f32; 2] = [360.0, 120.0];
/// The size and minimum size the root takes when it turns into a document window.
pub const DOCUMENT_WINDOW_SIZE: [f32; 2] = [1120.0, 760.0];
pub const DOCUMENT_WINDOW_MIN_SIZE: [f32; 2] = [760.0, 500.0];
/// How often the startup message checks whether the fonts have arrived.
const STARTUP_POLL: Duration = Duration::from_millis(100);

impl TexcelApp {
    /// Takes the font search result once it arrives and installs the fonts. Returns whether
    /// egui already draws with them; `set_fonts` takes effect on the next frame.
    pub(super) fn poll_system_fonts(&mut self, ctx: &egui::Context) -> bool {
        self.poll_sheet_font(ctx);
        if self.system_fonts.is_none() {
            let fonts = match &self.system_font_loader {
                Some(loader) => loader.poll(),
                None => Some(crate::system_fonts::SystemFonts::default()),
            };
            if let Some(fonts) = fonts {
                self.system_fonts = Some(fonts);
                self.system_font_loader = None;
                self.sync_fonts(ctx);
            }
        }
        let ready = self.system_fonts.is_some()
            && ctx.fonts(|fonts| fonts.families().contains(&grid_font_family(false)));
        if !ready {
            ctx.request_repaint_after(STARTUP_POLL);
        } else if self.startup_window_shown {
            self.startup_window_shown = false;
            grow_startup_window(ctx);
        }
        ready
    }
}

/// Draws the startup message in the middle of the root. The panel paints the theme's
/// background; without it eframe's fixed near-black clear colour shows through.
pub(super) fn draw_startup_message(ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.centered_and_justified(|ui| {
            ui.label(STARTUP_MESSAGE);
        });
    });
}

/// Turns the small startup window into a document window of the first window's size (the
/// usual size, fitted to the screen), about the same centre, so the document appears where
/// the message was.
fn grow_startup_window(ctx: &egui::Context) {
    let size = Vec2::from(super::document_window_size());
    if let Some(outer) = ctx.input(|input| input.viewport().outer_rect) {
        let position = (outer.center() - size / 2.0).max(Pos2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::from(
        DOCUMENT_WINDOW_MIN_SIZE,
    )));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
}
