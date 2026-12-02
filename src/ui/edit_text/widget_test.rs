use super::*;

#[test]
// New typing drawn before the session catches up takes the style on its left.
fn frame_styles_carry_the_left_style_into_new_typing() {
    let mut rich = RichText::plain("ab");
    rich.styles[0].bold = true;
    let styles = frame_styles(&rich, "aXb");
    assert_eq!(styles.len(), 3);
    assert!(styles[0].bold && styles[1].bold && !styles[2].bold);
}
