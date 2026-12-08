//!  Implements the native screen, editing actions, and a grid that virtualizes both directions.
//!
//!  The screen keeps one edit buffer. The grid draws only visible cells, and committed
//!  content changes all go through the `Document` command path.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Id, Key, Pos2, Rect, Sense, Stroke, Vec2,
};
use egui::text::{CCursor, CCursorRange};

use crate::calc::{
    CalculationChange, CalculationSnapshot, CalculationWorker, FormulaResultSnapshot,
};
use crate::clipboard::{
    ClipboardCell, CopyFormat, PasteOptions, create_html_clipboard, format_ranges_plain_text,
    format_ranges_plain_text_with_alignments, read_system_html_if_matching, write_system_clipboard,
    write_system_text,
};
use crate::conversion_report::{ImportReport, ImportReportState};
use crate::csv_adapter::{CsvCellChange, EncodingChoice};
use crate::document::{
    CalcStatus, Cell, CellAddress, CellDisplayMode, CellHyperlink, CellInput, CellRange,
    ColumnLayout, Document, DocumentId, EditMode, EditSession, FrozenPanes, InputAction, InputKey,
    LayoutTarget, LayoutValue, MAX_COLUMNS, MAX_ROWS, StructureAxis, StructureOperation, TableId,
    TableLayout, Workspace,
};
use crate::export::{
    ExportFormat, ExportOptions, ExportRequest, ExportScope, ExportSource, ExportTableMeta,
    FormulaOutput, MarkdownHeader, ModifierOutput, PreparedExport,
};
use crate::file_worker::{
    FileIdentity, FileOperation, FileResultKind, FileWorker, JobToken, LoadPreviewChunk,
    LoadPreviewRow, LoadProgressKind, LoadStage, SaveExpectation, SubmitError,
};
use crate::i18n::{Language, Message, context_message, context_text, text};
use crate::markdown_adapter::{MarkdownCellChange, MarkdownCellDisplay, SourceMark};
use crate::settings::{
    AppPreferences, LanguageChoice, SettingsEvent, SettingsFile, SettingsSubmitError,
    SettingsWorker, SheetFont, ThemeChoice, WrapMode, app_settings_path, normalize_recent_path,
    normalize_settings_path,
};
use crate::source::SourceDocument;
use crate::structure::{ClipboardPasteRequest, StructureRequest, StructureTableMeta};

use grid_theme::GridThemePalette;

mod about_dialog;
mod app_host;
mod appearance_dialog;
mod chrome;
mod footer;
mod formula_bar;
mod formula_functions;
mod grid_focus;
mod grid_theme;
#[cfg(any(test, target_os = "macos"))]
pub(crate) use about_dialog::APP_COPYRIGHT;
mod input_sequence;
mod menu_focus;
mod pending_checks;
mod pending_state;
mod status_notice;
mod text_parsing;
mod ui_constants;
mod visual;
mod window_state;

pub use app_host::TexcelAppHost;

/// Attaches the current shared menu to an additional Winit window on Windows.
#[cfg(target_os = "windows")]
pub(crate) fn attach_windows_native_menu(hwnd: isize) -> Option<isize> {
    app_host::attach_native_menu_to_window(hwnd)
}

use self::pending_state::*;
#[cfg(any(test, not(any(target_os = "macos", target_os = "windows"))))]
pub(super) use menu_focus::SharedEditMenuTarget;
pub(super) use menu_focus::{context_has_ime_event, name_box_id};
use text_parsing::*;

use self::ui_constants::*;

mod app_state;
pub use app_state::TexcelApp;

mod app_adapter;
mod app_close;
mod app_helpers;
mod app_misc;
mod app_preferences;
mod app_settings;
mod app_startup;
mod app_window;
mod autofit;
mod calculation;
mod calculation_results;
mod cell_edit;
mod cell_links;
mod cell_paint;
mod clipboard;
mod close_transactions;
mod commands;
mod completion_notice;
mod copy_options_dialog;
mod data_edit_actions;
mod data_edit_dialog;
mod dialog_state;
mod display_mode_bar;
mod document_lifecycle;
mod document_names;
mod edit_text;
mod export;
mod export_dialogs;
mod export_report_dialogs;
mod file_dialogs;
mod file_open;
mod file_result_analysis;
mod file_result_export;
mod file_result_failure;
mod file_result_load;
mod file_result_save;
mod file_result_structure;
mod file_results;
mod fill_preview;
mod font_setup;
mod format_actions;
mod formula_reference_actions;
mod formula_reference_input;
mod formula_references;
mod grid;
mod grid_accessibility;
mod grid_context;
mod grid_events;
mod grid_geometry;
mod grid_layout;
mod grid_scale;
mod grid_segment;
mod grid_selection;
mod help_window;
mod ime;
mod keyboard;
mod keyboard_navigation;
mod layout_dialog;
mod load_preview;
mod markdown_alignment;
mod markdown_cell_layout;
mod markdown_display;
mod markdown_format;
mod markdown_text_layout;
mod startup_window;
mod text_marks;
mod window_size;
pub use startup_window::{
    DOCUMENT_WINDOW_MIN_SIZE, DOCUMENT_WINDOW_SIZE, STARTUP_MESSAGE, STARTUP_WINDOW_SIZE,
};
pub use window_size::document_window_size;
mod markdown_view;
mod minimap;
mod open_queue;
mod opening_fit;
pub(super) mod opening_progress;
mod ordered_edit_input;
mod paste_special_dialog;
mod preferences;
mod recovery_maintenance;
mod recovery_ui;
mod report_rows;
mod retired_tables;
mod rich_edit;
mod row_selection;
mod save;
mod save_conflict;
mod search_actions;
mod search_dialog;
mod search_list;
mod search_navigation;
mod selection;
mod sheet_zoom_dialog;
mod structure_ops;
mod table_management;
mod top;
mod virtual_grid;

use self::app_helpers::*;
use self::app_misc::*;
use self::cell_paint::*;
use self::dialog_state::*;
use self::edit_text::*;
use self::fill_preview::FillPreview;
use self::font_setup::*;
use self::formula_references::*;
use self::grid_accessibility::*;
use self::grid_context::*;
use self::grid_geometry::*;
use self::grid_layout::*;
use self::grid_scale::*;
use self::grid_segment::*;
use self::grid_selection::*;
use self::markdown_alignment::*;
use self::markdown_cell_layout::*;
use self::markdown_display::*;
use self::markdown_text_layout::*;
use self::preferences::*;
use self::row_selection::*;
use self::text_marks::*;
use self::virtual_grid::*;

pub(crate) use self::cell_paint::{CellTextStyle, HorizontalAlignment};
pub(crate) use self::edit_text::cell_view_text as auto_fit_cell_view_text;
pub(crate) use self::markdown_cell_layout::markdown_cell_layout_job as auto_fit_markdown_cell_layout_job;
pub(crate) use self::markdown_text_layout::CellTextFormat;
pub(crate) use self::markdown_text_layout::apply_grid_bold as auto_fit_apply_grid_bold;
pub(crate) use self::markdown_text_layout::apply_grid_monospace as auto_fit_apply_grid_monospace;
pub(crate) use self::markdown_text_layout::cell_layout_job as auto_fit_cell_layout_job;

#[cfg(test)]
#[path = "ui_test.rs"]
mod tests;
#[cfg(test)]
pub(super) use tests::install_test_markdown_grid;

#[cfg(test)]
#[path = "ui_settings_test.rs"]
mod settings_tests;

#[cfg(test)]
#[path = "ui_accessibility_test.rs"]
mod accessibility_tests;

#[cfg(test)]
#[path = "ui_csv_format_test.rs"]
mod csv_format_tests;

#[cfg(test)]
#[path = "ui/startup_test.rs"]
mod startup_tests;

#[cfg(test)]
#[path = "ui/grid_interaction_test.rs"]
mod grid_interaction_tests;

#[cfg(test)]
#[path = "ui/table_alignment_action_test.rs"]
mod table_alignment_action_tests;

#[cfg(test)]
#[path = "ui/formula_reference_interaction_test.rs"]
mod formula_reference_interaction_tests;

#[cfg(test)]
#[path = "ui/search_data_enter_test.rs"]
mod search_data_enter_tests;

#[cfg(test)]
#[path = "ui/scenario_test.rs"]
mod scenario_tests;

#[cfg(test)]
#[path = "ui/grid_modes_test.rs"]
mod grid_modes_tests;

#[cfg(test)]
#[path = "ui/rich_edit_test.rs"]
mod rich_edit_tests;

#[cfg(test)]
#[path = "ui/sheet_selection_test.rs"]
mod sheet_selection_tests;

#[cfg(test)]
#[path = "ui/source_limit_test.rs"]
mod source_limit_tests;

#[cfg(test)]
#[path = "ui/markdown_format_test.rs"]
mod markdown_format_tests;

#[cfg(test)]
#[path = "ui/footer_test.rs"]
mod footer_tests;

#[cfg(test)]
#[path = "ui/window_state_test.rs"]
mod window_state_tests;

#[cfg(test)]
#[path = "ui/grid_ime_test.rs"]
mod grid_ime_tests;

#[cfg(test)]
#[path = "ui/fill_handle_test.rs"]
mod fill_handle_tests;

#[cfg(test)]
#[path = "ui/save_extent_test.rs"]
mod save_extent_tests;

#[cfg(test)]
#[path = "ui/header_extent_test.rs"]
mod header_extent_tests;

#[cfg(test)]
#[path = "ui/cell_colors_test.rs"]
mod cell_colors_tests;

#[cfg(test)]
#[path = "ui/formula_structure_test.rs"]
mod formula_structure_tests;

#[cfg(test)]
#[path = "ui/header_selection_test.rs"]
mod header_selection_tests;

#[cfg(test)]
#[path = "ui/freeze_view_test.rs"]
mod freeze_view_tests;
#[cfg(test)]
#[path = "ui/minimap_test.rs"]
mod minimap_tests;
#[cfg(test)]
#[path = "ui/opening_fit_test.rs"]
mod opening_fit_tests;
#[cfg(test)]
#[path = "ui/wrap_height_test.rs"]
mod wrap_height_tests;
