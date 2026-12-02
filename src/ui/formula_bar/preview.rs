//! The formula bar's one-line text shown outside its editor, and the editor's text menu.

use super::super::commands::AppCommand;
use super::super::*;

/// The formula bar's one-line text outside its editor, with the cell's live-editing styles.
#[derive(Clone)]
pub(super) struct FormulaBarPreview {
    /// The start of the editor text, for assistive technology.
    pub(super) plain: String,
    /// The same text as drawn: each line break as one `↲`, and in Markdown source each space
    /// or tab reference as its `·` or `⇥` mark.
    pub(super) shown: String,
    pub(super) styles: Option<Vec<crate::markdown_adapter::RichStyle>>,
    /// Byte ranges of `shown` drawn faint: the marks and the `<br>` tags of Markdown source.
    pub(super) faint: Vec<std::ops::Range<usize>>,
    /// For each character of `shown`, the index of the character of `plain` it starts at.
    source_chars: Vec<usize>,
    /// The sheet font and size the bar draws with.
    pub(super) font: FontId,
}

impl FormulaBarPreview {
    // Keeps the first part of the text with the styles of its characters. `markdown_source`
    // says the text is a Markdown cell's source, whose marks are drawn faint.
    pub(super) fn new(
        text: &str,
        styles: Option<&[crate::markdown_adapter::RichStyle]>,
        markdown_source: bool,
        font: FontId,
    ) -> Self {
        let plain = text_preview(text, 120).to_owned();
        let count = plain.chars().count();
        let marks = if markdown_source {
            crate::markdown_adapter::markdown_source_marks(&plain)
        } else {
            Vec::new()
        };
        let mut shown = String::with_capacity(plain.len());
        let mut faint = Vec::new();
        let mut source_chars = Vec::with_capacity(count);
        // Adds text to `shown`, faint or not. Its characters stand for the source characters
        // from `source` on, or all for `source` itself when the text is one mark.
        let mut push = |piece: &str, is_faint: bool, source: usize, one_mark: bool| {
            let start = shown.len();
            shown.push_str(piece);
            let count = piece.chars().count();
            source_chars
                .extend((0..count).map(|offset| source + if one_mark { 0 } else { offset }));
            if is_faint {
                faint.push(start..shown.len());
            }
        };
        let mut skip_until = 0;
        for (source, (index, character)) in plain.char_indices().enumerate() {
            if index < skip_until {
                continue;
            }
            if let Some((range, mark)) = marks.iter().find(|(range, _)| range.start == index) {
                // A reference shows as one mark; the caret maps it back to its start.
                match mark {
                    SourceMark::LineBreak => push(&plain[range.clone()], true, source, false),
                    SourceMark::Space => push("·", true, source, true),
                    SourceMark::Tab => push("⇥", true, source, true),
                }
                skip_until = range.end;
            } else if matches!(character, '\n' | '\r') {
                // One mark per line-ending character keeps the characters lined up.
                push("↲", true, source, true);
            } else {
                push(character.encode_utf8(&mut [0; 4]), false, source, true);
            }
        }
        Self {
            shown,
            styles: styles.map(|styles| styles.iter().take(count).copied().collect()),
            plain,
            faint,
            source_chars,
            font,
        }
    }

    /// The character of the editor text at a character position of the drawn text.
    pub(super) fn source_char(&self, shown_char: usize) -> usize {
        self.source_chars
            .get(shown_char)
            .copied()
            .unwrap_or_else(|| self.plain.chars().count())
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
