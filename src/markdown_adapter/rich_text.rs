//! Styled cell text that live editing shows, and the Markdown cell source that stores it.
//!
//! The editor keeps one style per character. Saving writes the fewest escapes that make the
//! source parse back to the same text and styles, and checks every candidate by parsing it again.

use super::*;

use crate::document::CellHyperlink;
use pulldown_cmark::LinkType;

// Marker choices tried in order; the first that parses back unchanged wins.
const MARKER_CHOICES: [(&str, &str); 4] = [("**", "*"), ("__", "*"), ("**", "_"), ("__", "_")];
// Escape levels from the fewest escapes to the full export escaping.
const ESCAPE_LEVELS: [u8; 3] = [0, 1, 2];

/// Character attributes that live editing can show and save as Markdown.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct RichStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    /// Index into [`RichText::links`].
    pub link: Option<usize>,
}

impl RichStyle {
    /// Returns this style without bold, italic, and strikethrough.
    pub fn without_emphasis(self) -> Self {
        Self {
            bold: false,
            italic: false,
            strike: false,
            ..self
        }
    }
}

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

/// Visible cell text with one style per character; `\n` is a line break.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RichText {
    pub text: String,
    pub styles: Vec<RichStyle>,
    pub links: Vec<CellHyperlink>,
}

// One open piece of inline syntax while writing nested markup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Level {
    Link(usize),
    Bold,
    Italic,
    Strike,
}

impl RichText {
    /// Builds unstyled text.
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            styles: vec![RichStyle::default(); text.chars().count()],
            links: Vec::new(),
        }
    }

    /// Reports whether every visible character in a character range has an attribute.
    /// Whitespace and line breaks do not count, because Markdown cannot show them styled.
    pub fn has_attribute(&self, attribute: RichAttribute, range: std::ops::Range<usize>) -> bool {
        let mut visible = false;
        for (index, character) in self.text.chars().enumerate() {
            if !range.contains(&index) || character.is_whitespace() {
                continue;
            }
            visible = true;
            let mut style = self.styles[index];
            if !*attribute.flag(&mut style) {
                return false;
            }
        }
        visible
    }

    /// Sets an attribute on every character of a range except line breaks. The range's
    /// format replaces any partial format of the same kind inside it.
    pub fn set_attribute(
        &mut self,
        attribute: RichAttribute,
        range: std::ops::Range<usize>,
        on: bool,
    ) {
        for (index, character) in self.text.chars().enumerate() {
            if range.contains(&index) && character != '\n' {
                *attribute.flag(&mut self.styles[index]) = on;
            }
        }
    }

    /// Returns the link of a style, if any.
    pub fn link_of(&self, style: RichStyle) -> Option<&CellHyperlink> {
        style.link.and_then(|index| self.links.get(index))
    }

    /// Returns the index of a link, adding it when it is new.
    pub fn link_index(&mut self, link: CellHyperlink) -> usize {
        if let Some(index) = self.links.iter().position(|existing| *existing == link) {
            return index;
        }
        self.links.push(link);
        self.links.len() - 1
    }

    // Appends one character with its style; line breaks never carry a style.
    fn push_char(&mut self, character: char, style: RichStyle) {
        self.text.push(character);
        self.styles.push(if character == '\n' {
            RichStyle::default()
        } else {
            style
        });
    }

    /// Reads a Markdown cell source as a table cell, or returns `None` when the cell holds
    /// syntax that styled text cannot keep (images, raw HTML other than `<br>`, references).
    pub fn parse_cell_source(source: &str) -> Option<Self> {
        let wrapped = format!("| {} |\n| --- |\n", escape_table_cell(source));
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_GFM;
        let mut builder = InlineDisplayBuilder::default();
        let mut style = InlineStyleState::default();
        let mut in_cell = false;
        for (event, range) in Parser::new_ext(&wrapped, options).into_offset_iter() {
            match event {
                Event::Start(Tag::TableCell) => in_cell = true,
                Event::End(TagEnd::TableCell) => break,
                _ if !in_cell => (),
                Event::Start(Tag::Strong) => style.bold += 1,
                Event::Start(Tag::Emphasis) => style.italic += 1,
                Event::Start(Tag::Strikethrough) => style.strike += 1,
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }) => {
                    if !matches!(
                        link_type,
                        LinkType::Inline | LinkType::Autolink | LinkType::Email
                    ) {
                        return None;
                    }
                    style.links.push(CellHyperlink {
                        target: dest_url.to_string(),
                        tooltip: (!title.is_empty()).then(|| title.to_string()),
                        location: false,
                    });
                }
                Event::End(TagEnd::Strong) => style.bold = style.bold.saturating_sub(1),
                Event::End(TagEnd::Emphasis) => style.italic = style.italic.saturating_sub(1),
                Event::End(TagEnd::Strikethrough) => {
                    style.strike = style.strike.saturating_sub(1);
                }
                Event::End(TagEnd::Link) => {
                    style.links.pop();
                }
                Event::Text(text) => {
                    builder.push(&text, style.run(false), Some(range), Some(&wrapped), false);
                }
                Event::Code(text) => {
                    builder.push(&text, style.run(true), Some(range), Some(&wrapped), false);
                }
                Event::InlineHtml(html) | Event::Html(html) if is_markdown_break(&html) => {
                    builder.push("\n", style.run(false), None, None, false);
                }
                _ => return None,
            }
        }
        let display = builder.finish(&wrapped);
        let mut rich = Self::default();
        let mut marker_pending = display.literal_marker_consumed;
        for run in &display.runs {
            let text = run.text.as_deref()?;
            let link = run.link.then(|| {
                rich.link_index(CellHyperlink {
                    target: run.link_target.clone().unwrap_or_default(),
                    tooltip: run.link_tooltip.clone(),
                    location: false,
                })
            });
            let style = RichStyle {
                bold: run.bold,
                italic: run.italic,
                strike: run.strike,
                code: run.code,
                link,
            };
            // The consumed literal marker belongs to the first text run and shares its style.
            if marker_pending && !run.code {
                rich.push_char('\'', style);
                marker_pending = false;
            }
            for character in text.chars() {
                rich.push_char(character, style);
            }
        }
        Some(rich)
    }

    /// Reports whether two texts look the same once saved: emphasis on whitespace and any
    /// style on a line break are not visible in Markdown, so they are ignored.
    pub fn same_content(&self, other: &Self) -> bool {
        if self.text != other.text || self.styles.len() != other.styles.len() {
            return false;
        }
        self.text
            .chars()
            .zip(self.styles.iter().zip(&other.styles))
            .all(|(character, (left, right))| {
                character == '\n'
                    || (left.code == right.code
                        && self.link_of(*left) == other.link_of(*right)
                        && (character.is_whitespace()
                            || (left.bold == right.bold
                                && left.italic == right.italic
                                && left.strike == right.strike)))
            })
    }

    /// Writes the Markdown cell source with the fewest escapes that parse back unchanged.
    pub fn to_cell_source(&self) -> Option<String> {
        for level in ESCAPE_LEVELS {
            for markers in MARKER_CHOICES {
                let Some(candidate) = self.write(markers, level) else {
                    continue;
                };
                if Self::parse_cell_source(&candidate)
                    .is_some_and(|parsed| self.same_content(&parsed))
                {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// Writes the source, dropping emphasis that Markdown cannot express: first in `changed`
    /// (character range), then everywhere, then all styles. Returns the text actually kept.
    pub fn to_cell_source_lossy(&self, changed: std::ops::Range<usize>) -> Option<(String, Self)> {
        if let Some(source) = self.to_cell_source() {
            return Some((source, self.clone()));
        }
        let mut trial = self.clone();
        for style in trial
            .styles
            .iter_mut()
            .skip(changed.start)
            .take(changed.len())
        {
            *style = style.without_emphasis();
        }
        if let Some(source) = trial.to_cell_source() {
            return Some((source, trial));
        }
        for style in &mut trial.styles {
            *style = style.without_emphasis();
        }
        if let Some(source) = trial.to_cell_source() {
            return Some((source, trial));
        }
        let plain = Self::plain(&self.text);
        plain.to_cell_source().map(|source| (source, plain))
    }

    // Writes nested inline markup with one choice of markers and one escape level.
    fn write(&self, markers: (&str, &str), level: u8) -> Option<String> {
        let characters = self.text.chars().collect::<Vec<_>>();
        let styles = self.normalized_styles(&characters);
        let leading_end = characters
            .iter()
            .position(|character| !matches!(character, ' ' | '\t'))
            .unwrap_or(characters.len());
        let trailing_start = characters
            .iter()
            .rposition(|character| !matches!(character, ' ' | '\t'))
            .map_or(0, |index| index + 1);
        let mut output = String::with_capacity(self.text.len() + 8);
        let mut open = Vec::<Level>::new();
        let mut index = 0;
        while index < characters.len() {
            let style = styles[index];
            let end = (index..characters.len())
                .find(|next| styles[*next] != style || characters[*next] == '\n')
                .map_or(characters.len(), |next| {
                    if next == index { index + 1 } else { next }
                });
            let desired = if characters[index] == '\n' {
                Vec::new()
            } else {
                levels(style)
            };
            let keep = open
                .iter()
                .zip(&desired)
                .take_while(|(left, right)| left == right)
                .count();
            while open.len() > keep {
                let level = open.pop()?;
                output.push_str(&self.closer(level, markers)?);
            }
            for level in &desired[keep..] {
                output.push_str(opener(*level, markers));
                open.push(*level);
            }
            if characters[index] == '\n' {
                output.push_str("<br>");
            } else if style.code {
                let code = characters[index..end].iter().collect::<String>();
                output.push_str(&crate::export::markdown_code_markup(&code)?);
            } else {
                let in_link = style.link.is_some();
                for position in index..end {
                    let next = (position + 1 < end).then(|| characters[position + 1]);
                    let previous = position.checked_sub(1).map(|before| characters[before]);
                    let edge = position < leading_end || position >= trailing_start;
                    escape_char(
                        &mut output,
                        characters[position],
                        previous,
                        next,
                        edge,
                        in_link,
                        level,
                    );
                }
            }
            index = end;
        }
        while let Some(level) = open.pop() {
            output.push_str(&self.closer(level, markers)?);
        }
        Some(output)
    }

    // Clears styles Markdown cannot place: on line breaks and on whitespace at emphasis edges.
    fn normalized_styles(&self, characters: &[char]) -> Vec<RichStyle> {
        let mut styles = self.styles.clone();
        for (style, character) in styles.iter_mut().zip(characters) {
            if *character == '\n' {
                *style = RichStyle::default();
            }
        }
        trim_region_edges(characters, &mut styles, |style| &mut style.bold);
        trim_region_edges(characters, &mut styles, |style| &mut style.italic);
        trim_region_edges(characters, &mut styles, |style| &mut style.strike);
        styles
    }

    // Returns the text that ends one open level.
    fn closer(&self, level: Level, markers: (&str, &str)) -> Option<String> {
        Some(match level {
            Level::Link(index) => {
                let full = crate::export::markdown_inline_link_markup(self.links.get(index)?, "");
                full.get(1..)?.to_owned()
            }
            other => opener(other, markers).to_owned(),
        })
    }
}

// Lists the nested levels of one style from outermost to innermost.
fn levels(style: RichStyle) -> Vec<Level> {
    let mut levels = Vec::with_capacity(4);
    if let Some(index) = style.link {
        levels.push(Level::Link(index));
    }
    if style.bold {
        levels.push(Level::Bold);
    }
    if style.italic {
        levels.push(Level::Italic);
    }
    if style.strike {
        levels.push(Level::Strike);
    }
    levels
}

// Returns the text that starts one level.
fn opener(level: Level, (bold, italic): (&str, &str)) -> &'static str {
    match level {
        Level::Link(_) => "[",
        Level::Bold if bold == "__" => "__",
        Level::Bold => "**",
        Level::Italic if italic == "_" => "_",
        Level::Italic => "*",
        Level::Strike => "~~",
    }
}

// Turns a flag off on whitespace at both ends of every region where it is on.
fn trim_region_edges(
    characters: &[char],
    styles: &mut [RichStyle],
    flag: impl Fn(&mut RichStyle) -> &mut bool,
) {
    let mut index = 0;
    while index < styles.len() {
        if !*flag(&mut styles[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < styles.len() && *flag(&mut styles[index]) {
            index += 1;
        }
        let mut left = start;
        while left < index && characters[left].is_whitespace() {
            *flag(&mut styles[left]) = false;
            left += 1;
        }
        let mut right = index;
        while right > left && characters[right - 1].is_whitespace() {
            *flag(&mut styles[right - 1]) = false;
            right -= 1;
        }
    }
}

// Writes one plain character, escaping it only when Markdown could read it as syntax.
fn escape_char(
    output: &mut String,
    character: char,
    previous: Option<char>,
    next: Option<char>,
    edge: bool,
    in_link: bool,
    level: u8,
) {
    let escape = match character {
        ' ' if edge => return output.push_str("&#32;"),
        '\t' if edge => return output.push_str("&#9;"),
        '&' => {
            if level > 0 || next.is_some_and(|after| after.is_ascii_alphanumeric() || after == '#')
            {
                return output.push_str("&amp;");
            }
            false
        }
        '\\' => level > 0 || next.is_none_or(|after| after.is_ascii_punctuation()),
        '`' | '[' => true,
        ']' => in_link || level > 0,
        '<' => {
            level > 0
                || next.is_some_and(|after| {
                    after.is_ascii_alphabetic() || matches!(after, '/' | '!' | '?')
                })
        }
        '*' | '~' => level > 0,
        '_' => {
            level > 1
                || (level == 1
                    && !(previous.is_some_and(char::is_alphanumeric)
                        && next.is_some_and(char::is_alphanumeric)))
        }
        '{' | '}' | '>' => level > 1,
        _ => false,
    };
    if escape {
        output.push('\\');
    }
    output.push(character);
}

#[cfg(test)]
#[path = "rich_text_test.rs"]
mod tests;
