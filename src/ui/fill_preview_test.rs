use super::*;

// Builds a table with one column of values from A1 down.
fn table_with(values: &[CellInput]) -> Table {
    let mut table = Table::new(1, "Table");
    for (row, input) in values.iter().enumerate() {
        table.set_loaded_cell(
            CellAddress { row, column: 0 },
            Cell {
                input: input.clone(),
                imported_result: None,
                calculation: None,
            },
        );
    }
    table
}

// Prepares the preview of filling `target` from `source` in a fresh document.
fn preview_of(table: &Table, source: CellRange, target: CellRange) -> FillPreview {
    let ctx = egui::Context::default();
    let document = Document::new(7, "Book", &["Table"]);
    FillPreview::new(&ctx, &document, table, source, target).expect("a small fill has a preview")
}

fn range(start: (usize, usize), end: (usize, usize)) -> CellRange {
    CellRange {
        anchor: CellAddress {
            row: start.0,
            column: start.1,
        },
        head: CellAddress {
            row: end.0,
            column: end.1,
        },
    }
}

#[test]
// Relative parts move with the fill, absolute parts stay, and text in quotes is not a reference.
fn moved_formulas_follow_the_fill() {
    assert_eq!(moved_formula("=A1*2", 2, 0), "=A3*2");
    assert_eq!(moved_formula("=$A$1+B$1+$C1", 1, 1), "=$A$1+C$1+$C2");
    assert_eq!(moved_formula("=SUM(A1:B2)", 0, 1), "=SUM(B1:C2)");
    assert_eq!(moved_formula("=SUM(A:A)", 3, 1), "=SUM(B:B)");
    assert_eq!(moved_formula("=SUM(1:2)", 1, 4), "=SUM(2:3)");
    assert_eq!(moved_formula("=Sheet2!A1", 1, 0), "=Sheet2!A2");
    assert_eq!(moved_formula("=\"日本A1\"&A1", 1, 0), "=\"日本A1\"&A2");
    assert_eq!(moved_formula("=A1+B2", -1, 0), "=#REF!+B1");
    assert_eq!(moved_formula("plain", 1, 1), "plain");
}

#[test]
// Two numbers continue as a series; the source cells themselves are not previewed.
fn a_number_series_previews_its_next_values() {
    let table = table_with(&[CellInput::Number(10.0), CellInput::Number(20.0)]);
    let preview = preview_of(&table, range((0, 0), (1, 0)), range((0, 0), (4, 0)));
    assert!(!preview.covers(CellAddress { row: 1, column: 0 }));
    assert!(preview.covers(CellAddress { row: 2, column: 0 }));
    assert!(!preview.covers(CellAddress { row: 2, column: 1 }));
    let values = (2..5)
        .map(|row| {
            preview
                .cell_at(&table, CellAddress { row, column: 0 })
                .cell
                .map(|cell| cell.input)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        values,
        [30.0, 40.0, 50.0].map(|value| Some(CellInput::Number(value)))
    );
}

#[test]
// Text is copied as it is, and keeps pointing at its source for parsed Markdown; a formula
// shows with its references moved; an empty source cell empties the cell it fills.
fn copies_keep_text_and_move_formulas() {
    let mut table = table_with(&[
        CellInput::Text("**bold**".to_owned()),
        CellInput::Formula("=A1&\"!\"".to_owned()),
    ]);
    table.set_loaded_cell(
        CellAddress { row: 3, column: 0 },
        Cell {
            input: CellInput::Text("old".to_owned()),
            imported_result: None,
            calculation: None,
        },
    );
    let preview = preview_of(&table, range((0, 0), (2, 0)), range((0, 0), (5, 0)));
    let text = preview.cell_at(&table, CellAddress { row: 3, column: 0 });
    assert_eq!(
        text.cell.map(|cell| cell.input),
        Some(CellInput::Text("**bold**".to_owned()))
    );
    assert_eq!(text.copied_from, Some(CellAddress { row: 0, column: 0 }));
    let formula = preview.cell_at(&table, CellAddress { row: 4, column: 0 });
    assert_eq!(
        formula.cell.map(|cell| cell.input),
        Some(CellInput::Formula("=A4&\"!\"".to_owned()))
    );
    assert_eq!(formula.copied_from, None);
    // A3 is empty, so A6 would be emptied.
    assert!(
        preview
            .cell_at(&table, CellAddress { row: 5, column: 0 })
            .cell
            .is_none()
    );
}

#[test]
// A fill larger than the fill command accepts shows no values, only its outline.
fn an_oversized_fill_has_no_preview() {
    let table = table_with(&[CellInput::Number(1.0)]);
    let ctx = egui::Context::default();
    let document = Document::new(7, "Book", &["Table"]);
    assert!(
        FillPreview::new(
            &ctx,
            &document,
            &table,
            range((0, 0), (0, 0)),
            range((0, 0), (MAX_FORMAT_RANGE_CELLS, 0)),
        )
        .is_none()
    );
}
