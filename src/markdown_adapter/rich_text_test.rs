use super::*;

// Builds styled text from (text, style) pieces.
fn styled(pieces: &[(&str, RichStyle)]) -> RichText {
    let mut rich = RichText::default();
    for (text, style) in pieces {
        for character in text.chars() {
            rich.push_char(character, *style);
        }
    }
    rich
}

const BOLD: RichStyle = RichStyle {
    bold: true,
    italic: false,
    strike: false,
    code: false,
    link: None,
};
const ITALIC: RichStyle = RichStyle {
    bold: false,
    italic: true,
    strike: false,
    code: false,
    link: None,
};
const BOLD_ITALIC: RichStyle = RichStyle {
    bold: true,
    italic: true,
    strike: false,
    code: false,
    link: None,
};
const PLAIN: RichStyle = RichStyle {
    bold: false,
    italic: false,
    strike: false,
    code: false,
    link: None,
};

// Plain text keeps characters that Markdown would not read as syntax unescaped.
#[test]
fn plain_text_uses_the_fewest_escapes() {
    assert_eq!(
        RichText::plain("a_b").to_cell_source().as_deref(),
        Some("a_b")
    );
    assert_eq!(
        RichText::plain("1*2").to_cell_source().as_deref(),
        Some("1*2")
    );
    assert_eq!(
        RichText::plain("a|b").to_cell_source().as_deref(),
        Some("a|b")
    );
    assert_eq!(
        RichText::plain(r"C:\dir").to_cell_source().as_deref(),
        Some(r"C:\dir")
    );
    assert_eq!(
        RichText::plain("**x**").to_cell_source().as_deref(),
        Some(r"\*\*x\*\*")
    );
    assert_eq!(
        RichText::plain("`x`").to_cell_source().as_deref(),
        Some(r"\`x\`")
    );
}

// A typed line break is saved as `<br>` and read back as a line break.
#[test]
fn line_break_round_trips_as_br() {
    let rich = RichText::plain("a\nb");
    let source = rich.to_cell_source().expect("plain text is representable");
    assert_eq!(source, "a<br>b");
    let parsed = RichText::parse_cell_source(&source).expect("a break is representable");
    assert_eq!(parsed.text, "a\nb");
}

// Bold, italic, and nested emphasis survive a save and a reparse.
#[test]
fn emphasis_round_trips() {
    let rich = styled(&[("a ", PLAIN), ("bold", BOLD), (" c", PLAIN)]);
    assert_eq!(rich.to_cell_source().as_deref(), Some("a **bold** c"));

    let nested = styled(&[("x", BOLD), ("y", BOLD_ITALIC)]);
    let source = nested
        .to_cell_source()
        .expect("nested emphasis is representable");
    let parsed = RichText::parse_cell_source(&source).expect("the source parses");
    assert!(nested.same_content(&parsed), "{source}");

    let adjacent = styled(&[("x", ITALIC), ("y", BOLD_ITALIC)]);
    let source = adjacent
        .to_cell_source()
        .expect("adjacent emphasis is representable");
    let parsed = RichText::parse_cell_source(&source).expect("the source parses");
    assert!(adjacent.same_content(&parsed), "{source}");
}

// Emphasis on edge whitespace is moved outside the markers instead of breaking them.
#[test]
fn whitespace_at_emphasis_edges_stays_outside_markers() {
    let rich = styled(&[("a", PLAIN), (" b ", BOLD), ("c", PLAIN)]);
    assert_eq!(rich.to_cell_source().as_deref(), Some("a **b** c"));
}

// Leading apostrophes stay visible while editing and keep the literal marker.
#[test]
fn literal_marker_is_editable_text() {
    let parsed = RichText::parse_cell_source("'=A1").expect("a literal cell parses");
    assert_eq!(parsed.text, "'=A1");
    assert_eq!(parsed.to_cell_source().as_deref(), Some("'=A1"));
}

// Cells with images or other raw HTML stay in source editing.
#[test]
fn unsupported_syntax_is_not_rich_text() {
    assert!(RichText::parse_cell_source("![x](a.png)").is_none());
    assert!(RichText::parse_cell_source("a<span>b</span>").is_none());
    assert!(RichText::parse_cell_source("a<br>b").is_some());
}

// Links keep their target and title.
#[test]
fn links_round_trip() {
    let parsed =
        RichText::parse_cell_source("see [site](https://example.com \"Home\")").expect("parses");
    assert_eq!(parsed.text, "see site");
    let source = parsed.to_cell_source().expect("links are representable");
    let reparsed = RichText::parse_cell_source(&source).expect("parses");
    assert!(parsed.same_content(&reparsed));
    assert_eq!(
        reparsed.links[0].tooltip.as_deref(),
        Some("Home"),
        "{source}"
    );
}

// Leading spaces are kept with entities because the table trims cell edges.
#[test]
fn edge_spaces_are_kept() {
    let rich = RichText::plain("  a ");
    let source = rich.to_cell_source().expect("spaces are representable");
    let parsed = RichText::parse_cell_source(&source).expect("parses");
    assert_eq!(parsed.text, "  a ");
}

// Emphasis that Markdown cannot express is dropped from the changed range first.
#[test]
fn lossy_source_drops_emphasis_in_the_changed_range_first() {
    let rich = styled(&[("ok", BOLD), (" ", PLAIN), ("「a」", BOLD), ("b", PLAIN)]);
    let (source, kept) = rich
        .to_cell_source_lossy(3..6)
        .expect("plain text is always representable");
    assert!(kept.styles[0].bold, "{source}");
    let reparsed = RichText::parse_cell_source(&source).expect("parses");
    assert!(kept.same_content(&reparsed), "{source}");
}

// Japanese emphasis from the sample keeps its formatting when plain marks are typed before it.
#[test]
fn typed_marks_before_japanese_emphasis_are_escaped() {
    let mut rich = RichText::parse_cell_source("**重要**と*斜体*と~~旧仕様~~").expect("parses");
    for (index, character) in "*x*".chars().enumerate() {
        rich.text.insert(index, character);
        rich.styles.insert(index, RichStyle::default());
    }
    let source = rich.to_cell_source().expect("representable");
    assert!(source.starts_with(r"\*x\*"), "{source}");
    let reparsed = RichText::parse_cell_source(&source).expect("parses");
    assert!(rich.same_content(&reparsed), "{source}");
}

// A backslash escapes only ASCII punctuation, so the source and live editing read it differently.
#[test]
fn backslashes_escape_only_before_punctuation() {
    let source = r"\\ \ \abc\\\";
    let parsed = RichText::parse_cell_source(source).expect("plain text parses");
    assert_eq!(parsed.text, r"\ \ \abc\\");

    // Live typing keeps every backslash and escapes only those before punctuation or the end.
    let typed = RichText::plain(source);
    let saved = typed.to_cell_source().expect("plain text is representable");
    assert_eq!(saved, r"\\\ \ \abc\\\\\\");
    let reparsed = RichText::parse_cell_source(&saved).expect("saved text parses");
    assert_eq!(reparsed.text, source);
}

// Backslash cells keep their source on load and stay in their column in a compact row.
#[test]
fn backslash_cell_survives_file_load_and_compact_save() {
    use crate::markdown_adapter::{MarkdownCellChange, MarkdownDocument};
    let display = |markdown: &MarkdownDocument, row: usize, column: usize| {
        let value = &markdown.tables[0].rows[row][column].value;
        markdown
            .cell_display_text_for_search(0, row, column, value, crate::i18n::Language::English)
            .expect("plain cell has a display value")
    };

    let loaded = MarkdownDocument::parse(b"| A |\n| --- |\n| \\\\ \\ \\abc\\\\\\ |\n".to_vec())
        .expect("table parses");
    assert_eq!(loaded.tables[0].rows[1][0].value, r"\\ \ \abc\\\");
    assert_eq!(display(&loaded, 1, 0), r"\ \ \abc\\");

    // Write the live-edited source into a compact row and read it back.
    let compact =
        MarkdownDocument::parse(b"|A|B|\n|---|---|\n|x|y|\n".to_vec()).expect("table parses");
    let saved = RichText::plain(r"\\ \ \abc\\\")
        .to_cell_source()
        .expect("plain text is representable");
    let updated = compact
        .apply_changes(&[MarkdownCellChange {
            table: 0,
            row: 1,
            column: 0,
            value: saved.clone(),
        }])
        .expect("backslash cell is written");
    assert_eq!(updated.tables[0].rows[1].len(), 2);
    assert_eq!(updated.tables[0].rows[1][0].value, saved);
    assert_eq!(updated.tables[0].rows[1][1].value, "y");
    assert_eq!(display(&updated, 1, 0), r"\\ \ \abc\\\");
}
