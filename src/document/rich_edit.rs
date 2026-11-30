//! Styled text and its own undo history while a Markdown cell is edited in live mode.
//!
//! The cell source in `EditSession::buffer` stays the saved form. This state is the view the
//! editor shows; every change is written back to the source by the UI.

use crate::markdown_adapter::{RichStyle, RichText};

// How many in-edit undo steps are kept.
const MAX_UNDO_STEPS: usize = 100;

/// A character attribute that a format command turns on or off.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RichAttribute {
    Bold,
    Italic,
    Strike,
    Code,
}

impl RichAttribute {
    // Returns a mutable reference to this attribute in a style.
    fn flag(self, style: &mut RichStyle) -> &mut bool {
        match self {
            Self::Bold => &mut style.bold,
            Self::Italic => &mut style.italic,
            Self::Strike => &mut style.strike,
            Self::Code => &mut style.code,
        }
    }
}

// One restorable editor state: text, styles, pending typing style, and selection bytes.
#[derive(Clone, Debug)]
struct RichSnapshot {
    text: RichText,
    typing_style: Option<RichStyle>,
    anchor_byte: usize,
    cursor_byte: usize,
}

// The kind of change that consecutive edits are grouped by for undo.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ChangeKind {
    Insert,
    Delete,
    Replace,
}

/// The styled editor view of a Markdown cell being edited in live mode.
#[derive(Clone, Debug)]
pub struct RichEditState {
    pub text: RichText,
    /// The style for the next typed character after a format command with no selection.
    pub typing_style: Option<RichStyle>,
    /// The cell source last written from `text`; a different buffer means another command
    /// changed the source and the view must be rebuilt.
    pub synced_source: String,
    undo: Vec<RichSnapshot>,
    redo: Vec<RichSnapshot>,
    group: Option<ChangeKind>,
    composing_group: bool,
}

impl RichEditState {
    /// Starts a view for styled text that was read from `source`.
    pub fn new(text: RichText, source: String) -> Self {
        Self {
            text,
            typing_style: None,
            synced_source: source,
            undo: Vec::new(),
            redo: Vec::new(),
            group: None,
            composing_group: false,
        }
    }

    /// Ends the current typing group, so the next change starts a new undo step.
    pub fn break_group(&mut self) {
        self.group = None;
        self.typing_style = None;
    }

    // Saves the current state as one undo step and drops the redo steps.
    fn record(&mut self, anchor_byte: usize, cursor_byte: usize) {
        self.undo.push(RichSnapshot {
            text: self.text.clone(),
            typing_style: self.typing_style,
            anchor_byte,
            cursor_byte,
        });
        if self.undo.len() > MAX_UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Applies new editor text, moving styles with the unchanged parts and styling inserted
    /// characters. `selection` is the (anchor, cursor) byte selection before the change.
    /// Returns the changed character range in the new text.
    pub fn apply_text(
        &mut self,
        new_text: &str,
        selection: (usize, usize),
        composing: bool,
    ) -> std::ops::Range<usize> {
        let old_text = self.text.text.clone();
        let (prefix, old_end, new_end) = text_diff_range(&old_text, new_text);
        let start = old_text[..prefix].chars().count();
        let removed = old_text[prefix..old_end].chars().count();
        let inserted = &new_text[prefix..new_end];
        let kind = match (removed, inserted.is_empty()) {
            (0, _) => ChangeKind::Insert,
            (_, true) => ChangeKind::Delete,
            _ => ChangeKind::Replace,
        };
        let in_composition = composing || self.composing_group;
        let continues = in_composition && self.group.is_some()
            || self.group == Some(kind)
                && kind != ChangeKind::Replace
                && !inserted.contains(char::is_whitespace);
        if !continues {
            self.record(selection.0, selection.1);
        }
        self.group = Some(kind);
        self.composing_group = composing;

        let style = self.inserted_style(start, removed);
        let inserted_count = inserted.chars().count();
        let new_styles = inserted.chars().map(|character| {
            if character == '\n' {
                RichStyle::default()
            } else {
                style
            }
        });
        self.text
            .styles
            .splice(start..start + removed, new_styles.collect::<Vec<_>>());
        self.text.text = new_text.to_owned();
        if inserted_count > 0 {
            self.typing_style = None;
        }
        start..start + inserted_count
    }

    // Chooses the style of characters typed at `start` over `removed` characters.
    fn inserted_style(&self, start: usize, removed: usize) -> RichStyle {
        if let Some(style) = self.typing_style {
            return style;
        }
        let styles = &self.text.styles;
        let characters = self.text.text.chars().collect::<Vec<_>>();
        if removed > 0 {
            return styles.get(start).copied().unwrap_or_default();
        }
        let before = start
            .checked_sub(1)
            .filter(|index| characters.get(*index) != Some(&'\n'))
            .and_then(|index| styles.get(index).copied());
        let after = styles
            .get(start)
            .copied()
            .filter(|_| characters.get(start) != Some(&'\n'));
        let Some(before) = before else {
            return after.map(RichStyle::without_emphasis).unwrap_or_default();
        };
        // Emphasis continues from the left; code and links only grow from inside.
        let after = after.unwrap_or_default();
        RichStyle {
            code: before.code && after.code,
            link: before.link.filter(|_| before.link == after.link),
            ..before
        }
    }

    /// Turns an attribute on or off for a character range, or for the next typed text when
    /// the range is empty. Returns the previous text so a caller can undo a rejected change.
    pub fn toggle(
        &mut self,
        attribute: RichAttribute,
        range: std::ops::Range<usize>,
        selection: (usize, usize),
    ) -> RichText {
        let previous = self.text.clone();
        self.record(selection.0, selection.1);
        self.group = None;
        if range.is_empty() {
            let mut style = self
                .typing_style
                .unwrap_or_else(|| self.inserted_style(range.start, 0));
            let flag = attribute.flag(&mut style);
            *flag = !*flag;
            self.typing_style = Some(style);
            return previous;
        }
        let characters = self.text.text.chars().collect::<Vec<_>>();
        let visible = |index: &usize| !characters[*index].is_whitespace();
        let all_on = range
            .clone()
            .filter(visible)
            .all(|index| *attribute.flag(&mut self.text.styles[index]));
        for index in range {
            if characters[index] != '\n' {
                *attribute.flag(&mut self.text.styles[index]) = !all_on;
            }
        }
        previous
    }

    /// Puts back the text a rejected toggle replaced and forgets its undo step.
    pub fn reject_toggle(&mut self, previous: RichText) {
        self.text = previous;
        self.undo.pop();
    }

    /// Replaces the view after another command changed the source, keeping an undo step.
    pub fn replace(&mut self, text: RichText, source: String, selection: (usize, usize)) {
        self.record(selection.0, selection.1);
        self.text = text;
        self.synced_source = source;
        self.break_group();
    }

    /// Steps back (or forward with `redo`) and returns the restored byte selection.
    pub fn step_history(
        &mut self,
        redo: bool,
        selection: (usize, usize),
    ) -> Option<(usize, usize)> {
        let snapshot = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        }?;
        let current = RichSnapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            typing_style: std::mem::replace(&mut self.typing_style, snapshot.typing_style),
            anchor_byte: selection.0,
            cursor_byte: selection.1,
        };
        if redo {
            self.undo.push(current);
        } else {
            self.redo.push(current);
        }
        self.group = None;
        Some((snapshot.anchor_byte, snapshot.cursor_byte))
    }
}

/// Finds the changed byte range between two strings: (prefix, old end, new end).
pub fn text_diff_range(before: &str, after: &str) -> (usize, usize, usize) {
    let mut prefix = 0;
    for ((before_index, before_char), (_, after_char)) in
        before.char_indices().zip(after.char_indices())
    {
        if before_char != after_char {
            break;
        }
        prefix = before_index + before_char.len_utf8();
    }
    let before_tail = &before[prefix..];
    let after_tail = &after[prefix..];
    let mut common_suffix = 0;
    for (before_char, after_char) in before_tail.chars().rev().zip(after_tail.chars().rev()) {
        if before_char != after_char {
            break;
        }
        common_suffix += before_char.len_utf8();
    }
    (
        prefix,
        before.len().saturating_sub(common_suffix),
        after.len().saturating_sub(common_suffix),
    )
}

#[cfg(test)]
#[path = "rich_edit_test.rs"]
mod tests;
