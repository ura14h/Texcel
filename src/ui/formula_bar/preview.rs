//! The formula bar's one-line text shown outside its editor, and the editor's text menu.

use super::super::commands::AppCommand;
use super::super::*;

/// The formula bar's one-line text outside its editor, with the cell's live-editing styles.
#[derive(Clone)]
pub(super) struct FormulaBarPreview {
    /// The start of the editor text, for assistive technology.
    pub(super) plain: String,
    /// The same text with each line break shown as one `↲`, so characters still line up.
    pub(super) shown: String,
    pub(super) styles: Option<Vec<crate::markdown_adapter::RichStyle>>,
    /// Byte ranges of `shown` drawn faint: the `↲` marks and `<br>` tags in Markdown source.
    pub(super) faint: Vec<std::ops::Range<usize>>,
    /// The sheet font and size the bar draws with.
    pub(super) font: FontId,
}

impl FormulaBarPreview {
    // Keeps the first part of the text with the styles of its characters. `markdown_source`
    // says the text is a Markdown cell's source, whose `<br>` tags are drawn faint.
    pub(super) fn new(
        text: &str,
        styles: Option<&[crate::markdown_adapter::RichStyle]>,
        markdown_source: bool,
        font: FontId,
    ) -> Self {
        let plain = text_preview(text, 120).to_owned();
        let count = plain.chars().count();
        let (shown, mut faint) = line_break_markers(&plain);
        if markdown_source {
            faint.extend(crate::markdown_adapter::markdown_break_ranges(&shown));
        }
        Self {
            shown,
            styles: styles.map(|styles| styles.iter().take(count).copied().collect()),
            plain,
            faint,
            font,
        }
    }

    // Lays out the preview text in the formula bar font with its styles.
    pub(super) fn galley(&self, ui: &egui::Ui) -> std::sync::Arc<egui::Galley> {
        let job = formula_bar_preview_job(
            ui,
            &self.shown,
            StyledText {
                styles: self.styles.as_deref(),
                faint: &self.faint,
            },
            self.font.clone(),
            ui.visuals().text_color(),
        );
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }
}

/// Shows the standard text editing commands for the formula bar editor; returns the clicked one.
pub(super) fn formula_bar_text_menu(menu: &mut egui::Ui) -> Option<AppCommand> {
    visual::prepare_context_menu(menu);
    let groups: [&[(&str, AppCommand)]; 3] = [
        &[
            ("top-undo", AppCommand::Undo),
            ("top-redo", AppCommand::Redo),
        ],
        &[
            ("action-cut", AppCommand::CutAs(CopyFormat::DisplayTsv)),
            ("action-copy", AppCommand::CopyAs(CopyFormat::DisplayTsv)),
            (
                "action-paste",
                AppCommand::PasteSystem(PasteOptions::default()),
            ),
        ],
        &[("action-select-all", AppCommand::SelectAll)],
    ];
    let mut chosen = None;
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            menu.separator();
        }
        for (label, command) in group {
            if menu
                .button(crate::i18n::context_text(menu.ctx(), label))
                .clicked()
            {
                chosen = Some(command.clone());
                menu.close();
            }
        }
    }
    chosen
}
