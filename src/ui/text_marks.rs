//! Marks that stand for characters which are not drawn as content: a line break, a tab, a
//! no-break space, and a zero-width space. The bundled fonts have no glyphs for them, so a
//! placeholder letter is laid out unseen in their place and the mark is drawn here as lines.

use super::*;

#[cfg(test)]
#[path = "text_marks_test.rs"]
mod tests;

/// The marks drawn as lines: line break, tab, no-break space, zero-width space.
pub(crate) const SHAPE_MARKS: [char; 4] = ['↲', '⇥', '⍽', '⟂'];

/// Each mark is laid out as an ASCII letter, which every font has, in an unseen colour; the
/// letter keeps the mark's place and width, and the mark is drawn over it.
const PLACEHOLDERS: [(char, char); 4] = [('↲', 'n'), ('⇥', 't'), ('⍽', 's'), ('⟂', 'z')];

/// Returns the text to lay out for marks: each mark becomes its placeholder letter.
pub(crate) fn shape_mark_placeholders(marks: &str) -> String {
    marks
        .chars()
        .map(|mark| {
            PLACEHOLDERS
                .iter()
                .find(|(shape, _)| *shape == mark)
                .map_or(mark, |(_, placeholder)| *placeholder)
        })
        .collect()
}

// The mark a placeholder letter stands for.
fn mark_of_placeholder(placeholder: char) -> Option<char> {
    PLACEHOLDERS
        .iter()
        .find(|(_, letter)| *letter == placeholder)
        .map(|(mark, _)| *mark)
}

/// Turns a mark's format into one that lays its placeholder out unseen. Its colour moves into
/// a zero-width underline, which egui does not draw, for [`paint_text_marks`] to use.
pub(crate) fn shape_mark_format(format: &mut egui::TextFormat) {
    format.underline = Stroke::new(0.0, format.color);
    format.color = Color32::TRANSPARENT;
    format.background = Color32::TRANSPARENT;
}

// The colour a mark is drawn in, when the format came from `shape_mark_format`.
fn shape_mark_color(format: &egui::TextFormat) -> Option<Color32> {
    (format.color == Color32::TRANSPARENT
        && format.underline.width == 0.0
        && format.underline.color != Color32::TRANSPARENT)
        .then_some(format.underline.color)
}

/// Draws the marks of a galley painted at `galley_pos` as lines in their faint colour.
pub(crate) fn paint_text_marks(painter: &egui::Painter, galley: &egui::Galley, galley_pos: Pos2) {
    for (mark, rect, color) in mark_boxes(galley, galley_pos) {
        paint_mark(painter, mark, rect, color);
    }
}

/// Finds each mark laid out by `shape_mark_format`: the mark, its placeholder's box on the
/// screen, and its colour. A letter typed as content keeps its colour and is not a mark.
fn mark_boxes(galley: &egui::Galley, galley_pos: Pos2) -> Vec<(char, Rect, Color32)> {
    let job = &galley.job;
    let mut boxes = Vec::new();
    if !job
        .sections
        .iter()
        .any(|section| shape_mark_color(&section.format).is_some())
    {
        return boxes;
    }
    let mut sections = GlyphSections::new(job);
    for placed in &galley.rows {
        for glyph in &placed.row.glyphs {
            let section = sections.section_of(glyph);
            let Some(color) = shape_mark_color(&job.sections[section].format) else {
                continue;
            };
            let Some(mark) = mark_of_placeholder(glyph.chr) else {
                continue;
            };
            let origin = galley_pos + placed.pos.to_vec2();
            let rect = Rect::from_min_size(
                origin + Vec2::new(glyph.pos.x, glyph.pos.y - glyph.font_ascent),
                Vec2::new(glyph.advance_width, glyph.font_height),
            );
            boxes.push((mark, rect, color));
        }
        if placed.ends_with_newline {
            sections.skip_newline();
        }
    }
    boxes
}

/// Draws one mark inside the box of the placeholder that keeps its place.
fn paint_mark(painter: &egui::Painter, mark: char, rect: Rect, color: Color32) {
    let stroke = Stroke::new((rect.height() / 16.0).max(1.0), color);
    // The marks sit in the middle of the line box, about as tall as a lowercase letter.
    let size = rect.height() * 0.36;
    let left = rect.center().x - size * 0.5;
    let right = rect.center().x + size * 0.5;
    let middle = rect.center().y + rect.height() * 0.04;
    let top = middle - size * 0.5;
    let bottom = middle + size * 0.5;
    let head = size * 0.3;
    let line = |points: Vec<Pos2>| painter.add(egui::Shape::line(points, stroke));
    match mark {
        // A line down from the top right that turns left, ending in an arrowhead.
        '↲' => {
            let turn = Pos2::new(right, bottom);
            let tip = Pos2::new(left, bottom);
            line(vec![Pos2::new(right, top), turn, tip]);
            line(vec![
                tip + Vec2::new(head, -head),
                tip,
                tip + Vec2::new(head, head),
            ]);
        }
        // An arrow to the right that stops at a bar.
        '⇥' => {
            let tip = Pos2::new(right, middle);
            line(vec![Pos2::new(left, middle), tip]);
            line(vec![
                tip + Vec2::new(-head, -head),
                tip,
                tip + Vec2::new(-head, head),
            ]);
            line(vec![
                Pos2::new(right + stroke.width, top),
                Pos2::new(right + stroke.width, bottom),
            ]);
        }
        // A low open box, the shape of a visible space.
        '⍽' => {
            line(vec![
                Pos2::new(left, middle),
                Pos2::new(left, bottom),
                Pos2::new(right, bottom),
                Pos2::new(right, middle),
            ]);
        }
        // An upright line on a base line, for a space with no width.
        '⟂' => {
            line(vec![
                Pos2::new(rect.center().x, top),
                Pos2::new(rect.center().x, bottom),
            ]);
            line(vec![Pos2::new(left, bottom), Pos2::new(right, bottom)]);
        }
        _ => (),
    }
}
