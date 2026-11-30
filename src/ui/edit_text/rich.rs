use super::*;

/// Shows the styled live-editing view of a Markdown cell and writes changes to its source.
/// The selection bytes it returns index the styled text, like `EditSession::cursor_byte`.
pub(super) fn show_rich_edit_text(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: Id,
    edit: &mut EditSession,
    widget: CellEditWidget,
) -> Option<BoundedEditOutput> {
    let focused = ctx.memory(|memory| memory.has_focus(id));
    if focused && !edit.composing {
        apply_rich_history_keys(ctx, id, edit);
    }
    let rich = edit.rich.as_ref()?.text.clone();
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_else(|| {
        // Seed a fresh editor with the session's selection.
        let mut state = egui::widgets::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(local_char_offset(&rich.text, edit.anchor_byte)),
            CCursor::new(local_char_offset(&rich.text, edit.cursor_byte)),
        )));
        state
    });
    // The styled view keeps its own history, which also covers formatting.
    state.clear_undoer();
    egui::TextEdit::store_state(ctx, id, state);

    let mut text = rich.text.clone();
    let selection_before = (edit.anchor_byte, edit.cursor_byte);
    let output = show_cell_edit_widget(ui, &mut text, id, widget, Some(&rich));
    let changed = text != rich.text;
    if changed && !edit.set_editor_text(&text, selection_before) {
        edit.rich_format_dropped = true;
    }
    let editor_text = edit.editor_text().to_owned();
    if let Some(range) = output.cursor_range {
        edit.cursor_byte = byte_index_for_char(&editor_text, range.primary.index.0);
        if !keep_recovered_anchor(ctx, edit, &output.response) {
            edit.anchor_byte = byte_index_for_char(&editor_text, range.secondary.index.0);
            edit.preserve_recovered_anchor = false;
        }
        // Moving the caret ends a typing group and forgets a pending typing style.
        if !changed
            && (edit.anchor_byte, edit.cursor_byte) != selection_before
            && let Some(rich) = &mut edit.rich
        {
            rich.break_group();
        }
    }
    if changed && editor_text != text {
        // Formatting was dropped or the text was refused; show what the session kept.
        set_editor_selection(ctx, id, &editor_text, edit.anchor_byte, edit.cursor_byte);
    }
    let selection_bytes = output.cursor_range.map(|range| {
        let sorted = range.as_sorted_char_range();
        byte_index_for_char(&editor_text, usize::from(sorted.start))
            ..byte_index_for_char(&editor_text, usize::from(sorted.end))
    });
    Some(BoundedEditOutput {
        rows: output.galley.rows.len(),
        response: output.response,
        selection_bytes,
    })
}

// Takes Undo and Redo keys away from the text widget and steps the styled history.
fn apply_rich_history_keys(ctx: &egui::Context, id: Id, edit: &mut EditSession) {
    let steps = ctx.input_mut(|input| {
        let mut steps = Vec::new();
        input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let redo = (modifiers.matches_logically(egui::Modifiers::COMMAND) && *key == Key::Y)
                || (modifiers.matches_logically(egui::Modifiers::SHIFT | egui::Modifiers::COMMAND)
                    && *key == Key::Z);
            let undo = modifiers.matches_logically(egui::Modifiers::COMMAND) && *key == Key::Z;
            if redo || undo {
                steps.push(redo);
                false
            } else {
                true
            }
        });
        steps
    });
    for redo in steps {
        let selection = (edit.anchor_byte, edit.cursor_byte);
        let Some(restored) = edit
            .rich
            .as_mut()
            .and_then(|rich| rich.step_history(redo, selection))
        else {
            continue;
        };
        edit.write_rich_source(0..0);
        let text = edit.editor_text().to_owned();
        edit.anchor_byte = clamp_byte_boundary(&text, restored.0);
        edit.cursor_byte = clamp_byte_boundary(&text, restored.1);
        set_editor_selection(ctx, id, &text, edit.anchor_byte, edit.cursor_byte);
    }
}

/// Puts the text widget's selection at two byte offsets of its text.
pub(in crate::ui) fn set_editor_selection(
    ctx: &egui::Context,
    id: Id,
    text: &str,
    anchor_byte: usize,
    cursor_byte: usize,
) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(local_char_offset(
            text,
            clamp_byte_boundary(text, anchor_byte),
        )),
        CCursor::new(local_char_offset(
            text,
            clamp_byte_boundary(text, cursor_byte),
        )),
    )));
    egui::TextEdit::store_state(ctx, id, state);
}
