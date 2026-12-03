//! What a fill-handle drag would write, shown in the target cells while the handle is dragged.
//! The document does not change until the handle is released; the worker then fills the
//! range with the same rules (`Table::apply_fill`).

use super::*;
use crate::document::{
    MAX_FORMAT_RANGE_CELLS, SeriesKind, SeriesValue, Table, validate_series_source,
};
use ironcalc_base::expressions::{
    lexer::util::get_tokens, token::TokenType, types::ParsedReference,
};

/// The longest source line read on the UI thread to tell a series from a copy. A longer
/// source shows only the outline of the range it would fill.
const SERIES_SOURCE_LIMIT: usize = 10_000;
/// IronCalc reads a whole column `A:A` as rows 1 to this row, and a whole row `1:1` as columns
/// 1 to this column.
const LAST_ROW: i32 = 1_048_576;
const LAST_COLUMN: i32 = 16_384;

/// The fill a drag would make: its source, the range it would fill, and the series, if the
/// source reads as one.
#[derive(Clone)]
pub(super) struct FillPreview {
    source: CellRange,
    target: CellRange,
    series: Option<Arc<SeriesKind>>,
}

/// What a previewed cell shows.
pub(super) struct PreviewCell {
    /// The cell the fill would leave there; `None` when its source cell is empty.
    pub(super) cell: Option<Cell>,
    /// The source cell, when the fill copies its text unchanged, so its parsed Markdown can
    /// be reused.
    pub(super) copied_from: Option<CellAddress>,
}

impl FillPreview {
    /// Prepares the preview of filling `target` from `source`. Returns `None` when the fill
    /// would be refused for its size, or when its source is too long to read while dragging.
    pub(super) fn new(
        ctx: &egui::Context,
        document: &Document,
        table: &Table,
        source: CellRange,
        target: CellRange,
    ) -> Option<Self> {
        let (source_start, source_end) = source.normalized();
        let (target_start, target_end) = target.normalized();
        let area = (target_end.row - target_start.row + 1)
            .saturating_mul(target_end.column - target_start.column + 1);
        if area > MAX_FORMAT_RANGE_CELLS {
            return None;
        }
        // Only a single row or column can be a series; a block is always copied.
        let line = if source_start.column == source_end.column {
            Some(source_end.row - source_start.row + 1)
        } else if source_start.row == source_end.row {
            Some(source_end.column - source_start.column + 1)
        } else {
            None
        };
        let series = match line {
            Some(length) if length > SERIES_SOURCE_LIMIT => return None,
            Some(_) => {
                // Read the source once per drag direction, not on every frame.
                let key = Id::unique((
                    "texcel_fill_preview_series",
                    document.id,
                    document.revision,
                    table.id,
                    (source_start.row, source_start.column),
                    (source_end.row, source_end.column),
                    target_start.row == target_end.row,
                    target_start.column == target_end.column,
                ));
                ctx.data(|data| data.get_temp::<Option<Arc<SeriesKind>>>(key))
                    .unwrap_or_else(|| {
                        let series = validate_series_source(
                            table,
                            source_start,
                            source_end,
                            target_start,
                            target_end,
                        )
                        .ok()
                        // A formula series is a copy whose references move.
                        .filter(|kind| !matches!(kind, SeriesKind::Formula))
                        .map(Arc::new);
                        ctx.data_mut(|data| data.insert_temp(key, series.clone()));
                        series
                    })
            }
            None => None,
        };
        Some(Self {
            source,
            target,
            series,
        })
    }

    /// True for a cell the fill would write: inside the target and outside the source.
    pub(super) fn covers(&self, address: CellAddress) -> bool {
        let inside = |(start, end): (CellAddress, CellAddress)| {
            (start.row..=end.row).contains(&address.row)
                && (start.column..=end.column).contains(&address.column)
        };
        inside(self.target.normalized()) && !inside(self.source.normalized())
    }

    /// The cell the fill would leave at `address`, a cell it covers.
    pub(super) fn cell_at(&self, table: &Table, address: CellAddress) -> PreviewCell {
        let from = self.source.repeated_source(address);
        let Some(seed) = table.cell(from) else {
            // An empty source cell empties the cells it fills.
            return PreviewCell {
                cell: None,
                copied_from: None,
            };
        };
        let mut cell = seed.clone();
        if let Some(series) = &self.series {
            let value = match series.value_for(address) {
                Ok(SeriesValue::Number(value)) => Some(CellInput::Number(value)),
                Ok(SeriesValue::Text(value)) => Some(CellInput::Text(value)),
                Ok(SeriesValue::Formula) | Err(_) => None,
            };
            if let Some(value) = value {
                cell.input = value;
                cell.imported_result = None;
                cell.calculation = None;
                return PreviewCell {
                    cell: Some(cell),
                    copied_from: None,
                };
            }
        }
        if let Some(formula) = crate::calc::formula_source(&seed.input, table.is_string_cell(from))
        {
            // The result is not known until the fill is calculated, so the moved formula shows.
            let rows = address.row as i64 - from.row as i64;
            let columns = address.column as i64 - from.column as i64;
            cell.input = CellInput::Formula(moved_formula(&formula, rows, columns));
            cell.imported_result = None;
            cell.calculation = None;
            return PreviewCell {
                cell: Some(cell),
                copied_from: None,
            };
        }
        PreviewCell {
            cell: Some(cell),
            copied_from: Some(from),
        }
    }
}

/// Moves the relative references of `formula` by `rows` and `columns`, as filling copies it.
/// A reference moved off the sheet becomes `#REF!`.
pub(super) fn moved_formula(formula: &str, rows: i64, columns: i64) -> String {
    let Some(body) = formula.strip_prefix('=') else {
        return formula.to_owned();
    };
    let characters = body.chars().collect::<Vec<_>>();
    let mut moved = String::from("=");
    let mut next = 0;
    for marked in get_tokens(body) {
        let replacement = match &marked.token {
            TokenType::Reference {
                row,
                column,
                absolute_row,
                absolute_column,
                ..
            } => moved_cell(
                &ParsedReference {
                    row: *row,
                    column: *column,
                    absolute_row: *absolute_row,
                    absolute_column: *absolute_column,
                },
                rows,
                columns,
            ),
            TokenType::Range { left, right, .. } => moved_range(left, right, rows, columns),
            _ => continue,
        };
        // Token positions count characters of the body, the end excluded.
        let (Ok(start), Ok(end)) = (usize::try_from(marked.start), usize::try_from(marked.end))
        else {
            continue;
        };
        if start < next || end > characters.len() || start > end {
            continue;
        }
        let token = characters[start..end].iter().collect::<String>();
        // A sheet name in front of the reference stays as written.
        let sheet = token.rfind('!').map_or("", |bang| &token[..=bang]);
        moved.extend(&characters[next..start]);
        moved.push_str(sheet);
        moved.push_str(replacement.as_deref().unwrap_or("#REF!"));
        next = end;
    }
    moved.extend(&characters[next..]);
    moved
}

// Writes one moved cell reference, or `None` when it leaves the sheet.
fn moved_cell(reference: &ParsedReference, rows: i64, columns: i64) -> Option<String> {
    let row = moved_index(reference.row, reference.absolute_row, rows, LAST_ROW)?;
    let column = moved_index(
        reference.column,
        reference.absolute_column,
        columns,
        LAST_COLUMN,
    )?;
    Some(format!(
        "{}{}{}{}",
        dollar(reference.absolute_column),
        column_name(column as usize - 1),
        dollar(reference.absolute_row),
        row
    ))
}

// Writes a moved range, keeping whole-column `A:B` and whole-row `1:2` ranges in that form.
fn moved_range(
    left: &ParsedReference,
    right: &ParsedReference,
    rows: i64,
    columns: i64,
) -> Option<String> {
    if left.row == 1 && right.row == LAST_ROW && left.absolute_row && right.absolute_row {
        let column = |reference: &ParsedReference| {
            moved_index(
                reference.column,
                reference.absolute_column,
                columns,
                LAST_COLUMN,
            )
            .map(|column| {
                format!(
                    "{}{}",
                    dollar(reference.absolute_column),
                    column_name(column as usize - 1)
                )
            })
        };
        return Some(format!("{}:{}", column(left)?, column(right)?));
    }
    if left.column == 1
        && right.column == LAST_COLUMN
        && left.absolute_column
        && right.absolute_column
    {
        let row = |reference: &ParsedReference| {
            moved_index(reference.row, reference.absolute_row, rows, LAST_ROW)
                .map(|row| format!("{}{row}", dollar(reference.absolute_row)))
        };
        return Some(format!("{}:{}", row(left)?, row(right)?));
    }
    Some(format!(
        "{}:{}",
        moved_cell(left, rows, columns)?,
        moved_cell(right, rows, columns)?
    ))
}

// Moves a one-based row or column number unless it is absolute; `None` off the sheet.
fn moved_index(index: i32, absolute: bool, offset: i64, last: i32) -> Option<i64> {
    let moved = if absolute {
        i64::from(index)
    } else {
        i64::from(index) + offset
    };
    (1..=i64::from(last)).contains(&moved).then_some(moved)
}

// The `$` that marks an absolute row or column.
fn dollar(absolute: bool) -> &'static str {
    if absolute { "$" } else { "" }
}

#[cfg(test)]
#[path = "fill_preview_test.rs"]
mod tests;
