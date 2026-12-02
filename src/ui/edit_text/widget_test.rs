use super::*;

#[test]
// Shows raw line endings as one marker each so caret indexes still match the text.
fn line_break_markers_keep_one_character_per_line_ending() {
    let text = "a\nb\r\nc";
    let (marked, marks) = line_break_markers(text);
    assert_eq!(marked, "a↲b↲↲c");
    assert_eq!(marked.chars().count(), text.chars().count());
    // Each mark is reported so it can be drawn faint.
    assert_eq!(
        marks
            .iter()
            .map(|range| &marked[range.clone()])
            .collect::<Vec<_>>(),
        ["↲"; 3]
    );
}

#[test]
// New typing drawn before the session catches up takes the style on its left.
fn frame_styles_carry_the_left_style_into_new_typing() {
    let mut rich = RichText::plain("ab");
    rich.styles[0].bold = true;
    let styles = frame_styles(&rich, "aXb");
    assert_eq!(styles.len(), 3);
    assert!(styles[0].bold && styles[1].bold && !styles[2].bold);
}
