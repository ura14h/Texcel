use super::*;

impl TexcelApp {
    /// Converts the OS standard UI text size into egui's scale for everything but the sheet.
    pub(super) fn ui_zoom(&self) -> f32 {
        ui_zoom()
    }

    /// Whether the active document shows its source.
    fn active_mode_is_source(&self) -> bool {
        self.workspace.active_document().is_some_and(|document| {
            document.display_mode == crate::document::DocumentDisplayMode::Source
        })
    }

    /// The sheet font and size of the active document's display mode.
    pub(super) fn mode_font(&self) -> &crate::settings::SheetFontChoice {
        if self.active_mode_is_source() {
            &self.source_font
        } else {
            &self.live_font
        }
    }

    /// The formula bar's font for the active document's display mode.
    pub(super) fn active_formula_bar_font(&self) -> FontId {
        formula_bar_font(self.mode_font().points, self.active_mode_is_source())
    }

    /// Returns the factor the grid applies on top of the UI scale: the text size of the
    /// current display mode and this window's zoom. Dividing by the UI scale cancels the zoom
    /// egui applies everywhere.
    pub(super) fn grid_scale(&self) -> f32 {
        sheet_scale(self.mode_font().points, self.sheet_zoom.0) / self.ui_zoom()
    }

    /// Updates the app-wide sheet fonts and sizes of both display modes and applies them to
    /// every window.
    pub(super) fn set_sheet_fonts(
        &mut self,
        ctx: &egui::Context,
        live: crate::settings::SheetFontChoice,
        source: crate::settings::SheetFontChoice,
    ) {
        let clamp = |mut choice: crate::settings::SheetFontChoice, current: f32| {
            choice.points = if choice.points.is_finite() {
                choice.points.clamp(
                    crate::settings::MIN_SHEET_FONT_POINTS,
                    crate::settings::MAX_SHEET_FONT_POINTS,
                )
            } else {
                current
            };
            choice
        };
        let live = clamp(live, self.live_font.points);
        let source = clamp(source, self.source_font.points);
        if live == self.live_font && source == self.source_font {
            return;
        }
        if live.points != self.live_font.points || source.points != self.source_font.points {
            self.font_layout_generation = self.font_layout_generation.saturating_add(1);
        }
        if live != self.live_font {
            self.live_font = live;
            self.mark_app_preference_change(AppPreferenceField::LiveFont);
        }
        if source != self.source_font {
            self.source_font = source;
            self.mark_app_preference_change(AppPreferenceField::SourceFont);
        }
        self.apply_appearance(ctx);
        self.invalidate_shared_window_appearance(ctx);
    }

    /// Changes this window's sheet zoom and keeps the same cells at the top left.
    pub(super) fn set_sheet_zoom(&mut self, zoom: f32) {
        self.set_sheet_zoom_at(zoom, None);
    }

    /// Changes this window's sheet zoom. With an anchor, the shown table keeps the cell at
    /// that offset from the sheet's top-left corner in place; other tables keep their top
    /// left cells.
    fn set_sheet_zoom_at(&mut self, zoom: f32, anchor: Option<Vec2>) {
        let next = clamp_sheet_zoom(zoom);
        let previous = self.sheet_zoom.0;
        if (next - previous).abs() < f32::EPSILON {
            return;
        }
        let ratio = next / previous;
        let shown_here = self.workspace.active_document;
        let multi_window = self.multi_window_mode;
        for (document_id, document) in &mut self.workspace.documents {
            if multi_window && Some(*document_id) != shown_here {
                continue;
            }
            let active_table = document.active_table;
            for (table_id, view) in &mut document.views {
                // Headers and frozen panes grow with the zoom too, so the point under the
                // anchor moves by the anchor's offset times the change.
                let shift = anchor
                    .filter(|_| Some(*document_id) == shown_here && *table_id == active_table)
                    .map_or(Vec2::ZERO, |anchor| anchor * (ratio - 1.0));
                view.scroll.x = (view.scroll.x * ratio + shift.x).max(0.0);
                view.scroll.y = (view.scroll.y * ratio + shift.y).max(0.0);
            }
        }
        self.sheet_zoom = SheetZoom(next);
        self.request_scroll_to_selection = false;
    }

    /// Zooms the sheet around the pointer: 10% per wheel notch, and smoothly by a pinch. The
    /// zoom shown is whole percents, so the exact pinched value is kept between frames: small
    /// steps add up instead of rounding away. So is the part of a wheel notch not yet turned.
    pub(super) fn zoom_sheet_by(
        &mut self,
        ctx: &egui::Context,
        input: SheetZoomInput,
        anchor: Vec2,
    ) {
        let exact_key = Id::unique(("texcel_sheet_pinch_zoom", ctx.viewport_id()));
        let notch_key = Id::unique(("texcel_sheet_wheel_notches", ctx.viewport_id()));
        let current = self.sheet_zoom.0;
        let exact = ctx
            .data(|data| data.get_temp::<f32>(exact_key))
            .filter(|exact| (clamp_sheet_zoom(*exact) - current).abs() < f32::EPSILON)
            .unwrap_or(current);
        let pinched = (exact * input.pinch).clamp(MIN_SHEET_ZOOM, MAX_SHEET_ZOOM);
        let carried = ctx
            .data(|data| data.get_temp::<f32>(notch_key))
            .unwrap_or(0.0);
        let (next, carried) = step_sheet_zoom_by_notches(pinched, carried, input.notches);
        ctx.data_mut(|data| {
            data.insert_temp(exact_key, next);
            data.insert_temp(notch_key, carried);
        });
        self.set_sheet_zoom_at(next, Some(anchor));
    }

    // Handle keyboard shortcuts that change this window's sheet zoom.
    pub(super) fn handle_zoom_shortcuts(&mut self, ctx: &egui::Context) {
        let focused_id = ctx.memory(|memory| memory.focused());
        let grid_owns_keyboard = self.grid_focused
            && !self.suppress_grid_keyboard
            && self.grid_keyboard_owner.is_some()
            && focused_id == self.grid_keyboard_owner;
        if self.edit.is_editing()
            || self.suppress_grid_keyboard
            || (ctx.egui_wants_keyboard_input() && !grid_owns_keyboard)
        {
            return;
        }
        let zoom = self.sheet_zoom.0;
        let action = ctx.input_mut(|input| {
            use egui::gui_zoom::kb_shortcuts;
            if input.consume_shortcut(&kb_shortcuts::ZOOM_RESET) {
                Some(1.0)
            } else if input.consume_shortcut(&kb_shortcuts::ZOOM_IN)
                || input.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY)
            {
                Some(step_sheet_zoom(zoom, true))
            } else if input.consume_shortcut(&kb_shortcuts::ZOOM_OUT) {
                Some(step_sheet_zoom(zoom, false))
            } else {
                None
            }
        });
        if let Some(zoom) = action {
            self.set_sheet_zoom(zoom);
        }
    }

    // Save settings and resolve pending edits before closing the app.
    pub(super) fn handle_app_close_request(&mut self, ctx: &egui::Context) {
        let viewport_close_requested = ctx.input(|input| input.viewport().close_requested());
        let menu_quit_requested = std::mem::take(&mut self.app_exit_start_pending);
        #[cfg(target_os = "macos")]
        let native_terminate_requested = crate::macos_app::take_terminate_request();
        #[cfg(not(target_os = "macos"))]
        let native_terminate_requested = false;
        if menu_quit_requested || native_terminate_requested {
            self.app_exit_transaction = true;
        }
        if !viewport_close_requested && !native_terminate_requested && !menu_quit_requested {
            return;
        }
        let was_hidden = ctx.input(|input| input.viewport().visible() == Some(false));
        if !self.app_close_discard_pending
            && !self.app_close_waiting_recovery_removal
            && (self.app_close_waiting_recovery_maintenance || self.recovery_maintenance_pending())
        {
            if !self.app_close_waiting_recovery_maintenance {
                self.failed_recovery_maintenance.clear();
                self.app_close_recovery_maintenance_failed = false;
                self.app_close_waiting_recovery_maintenance = true;
            }
            self.app_close_after_recovery_maintenance = Some(
                self.app_close_after_recovery_maintenance.unwrap_or(false)
                    || native_terminate_requested,
            );
            if viewport_close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if native_terminate_requested || was_hidden {
                Self::show_window_for_close_prompt(ctx);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        if self.app_close_discard_exit_ready {
            let approved_state = self.app_close_discard_state_is_current()
                && !self.app_close_has_pending_operations();
            if approved_state {
                if native_terminate_requested {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                self.app_close_discard_exit_ready = false;
                self.app_close_discard_pending = false;
                self.app_close_discard_state = None;
                return;
            }
            self.abort_discard_exit(Message::new("status-app-close-save-failed"));
            if viewport_close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if native_terminate_requested || was_hidden {
                Self::show_window_for_close_prompt(ctx);
            }
            return;
        }
        if self.app_close_discard_pending || self.app_close_waiting_recovery_removal {
            if viewport_close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if native_terminate_requested || was_hidden {
                Self::show_window_for_close_prompt(ctx);
            }
            return;
        }
        let latest = self.settings_save_generation;
        let settings_failed = self.settings_failed_generation == Some(latest);
        if settings_failed && self.settings_exit_authorized_generation != Some(latest) {
            if self.settings_close_attempt_generation == Some(latest) {
                self.settings_exit_authorized_generation = Some(latest);
            } else {
                self.settings_close_attempt_generation = Some(latest);
                self.settings_failure_notice_visible = true;
                self.close_after_settings_save = false;
                self.status = Some(Message::new("status-settings-save-failed-before-exit"));
                if viewport_close_requested {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                if native_terminate_requested || was_hidden {
                    Self::show_window_for_close_prompt(ctx);
                }
                return;
            }
        }
        if self.app_close_needs_save() {
            self.app_close_dialog_open = true;
            if viewport_close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if native_terminate_requested || was_hidden {
                Self::show_window_for_close_prompt(ctx);
            }
            return;
        }
        if settings_failed && self.settings_exit_authorized_generation == Some(latest) {
            if self.app_exit_transaction && self.multi_window_mode {
                self.app_exit_ready = true;
            } else if native_terminate_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let pending = self.settings_write_requested
            || self.settings_pending_save.is_some()
            || self.settings_in_flight_generation.is_some()
            || self.settings_saved_generation < latest;
        if pending {
            self.close_after_settings_save = true;
            if viewport_close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            if native_terminate_requested || was_hidden {
                Self::show_window_for_close_prompt(ctx);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.app_exit_transaction && self.multi_window_mode {
            self.app_exit_ready = true;
        } else if native_terminate_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Restores a hidden window so the user can answer the close prompt.
    fn show_window_for_close_prompt(ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}
