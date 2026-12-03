use super::*;

// Matches the colons the Markdown separator row uses for each column alignment.
#[test]
fn alignment_marks_follow_the_markdown_separator() {
    assert_eq!(alignment_marks(None), (false, false));
    assert_eq!(
        alignment_marks(Some(MarkdownTableAlignment::Left)),
        (true, false)
    );
    assert_eq!(
        alignment_marks(Some(MarkdownTableAlignment::Center)),
        (true, true)
    );
    assert_eq!(
        alignment_marks(Some(MarkdownTableAlignment::Right)),
        (false, true)
    );
}

// A header partly hidden behind the frozen edge or the sheet's edge keeps its label in the
// middle of the part still shown.
#[test]
fn labels_center_in_the_shown_part_of_a_header() {
    let header = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(40.0, 30.0));
    let clip = Rect::from_min_max(Pos2::new(0.0, 20.0), Pos2::new(100.0, 100.0));
    assert_eq!(visible_center(header, clip), Pos2::new(20.0, 25.0));
    let clip = Rect::from_min_max(Pos2::new(10.0, 0.0), Pos2::new(30.0, 100.0));
    assert_eq!(visible_center(header, clip), Pos2::new(20.0, 15.0));
    // A header wholly inside its clip keeps its own center.
    let clip = Rect::from_min_max(Pos2::new(-5.0, -5.0), Pos2::new(100.0, 100.0));
    assert_eq!(visible_center(header, clip), header.center());
}
