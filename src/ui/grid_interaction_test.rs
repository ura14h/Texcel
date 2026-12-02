use super::*;
use egui_kittest::{
    Harness,
    kittest::{By, Queryable},
};

// Builds a keyboard event with the requested modifier state.
fn key_event(key: Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

// Sends one real input event through a complete app frame.
fn send_event(harness: &mut Harness<'_, TexcelApp>, event: egui::Event) {
    if let egui::Event::Key { modifiers, .. } = &event {
        harness.event(egui::Event::ModifiersChanged(*modifiers));
        harness.step();
    }
    harness.event(event);
    harness.step();
}

// Runs one real raw-input batch through the production adapter hook.
fn send_input_batch(
    harness: &mut Harness<'_, TexcelApp>,
    events: impl IntoIterator<Item = egui::Event>,
) {
    harness.input_mut().events.extend(events);
    let ctx = harness.ctx.clone();
    let mut raw = std::mem::take(harness.input_mut());
    eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut raw);
    *harness.input_mut() = raw;
    harness.step();
}

// Builds a grid harness with enough rows and columns for navigation gestures.
fn grid_harness(rows: usize, columns: usize) -> Harness<'static, TexcelApp> {
    grid_harness_with_step_dt(rows, columns, 0.25)
}

// Builds a grid harness with an explicit frame interval for timed pointer gestures.
fn grid_harness_with_step_dt(
    rows: usize,
    columns: usize,
    step_dt: f32,
) -> Harness<'static, TexcelApp> {
    let mut harness = Harness::builder()
        .with_size([900.0, 620.0])
        .with_step_dt(step_dt)
        .build_eframe(|creation| TexcelApp::new_with_settings_path(creation, None));
    install_test_markdown_grid(harness.state_mut(), rows, columns, "Grid interaction");
    harness.step();
    harness
}

// Verifies column edge drags change only the local width and row edges change nothing.
#[test]
fn header_boundary_drag_updates_local_dimensions_without_document_edits() {
    let mut harness = grid_harness(4, 4);
    let a1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .rect();
    let (document_id, table_id, revision, column_size) = {
        let document = harness.state().workspace.active_document().unwrap();
        let table = document.active_table().unwrap();
        let view = document.view(table.id).unwrap();
        (
            document.id,
            table.id,
            document.revision,
            view.layout.column_width_pixels(0) as f32,
        )
    };
    let column_edge = Pos2::new(a1.right(), a1.top() - HEADER_HEIGHT / 2.0);
    send_event(&mut harness, egui::Event::PointerMoved(column_edge));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: column_edge,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let column_end = column_edge + Vec2::new(32.0, 0.0);
    send_event(&mut harness, egui::Event::PointerMoved(column_end));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: column_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let column = harness.state().workspace.documents[&document_id]
        .view(table_id)
        .unwrap()
        .layout
        .column(0)
        .expect("a resized column has a local layout value");
    assert!(column.width.unwrap_or_default() > ((column_size - 5.0) / 7.0) as f64);

    let a1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 remains visible")
        .rect();
    let row_edge = Pos2::new(a1.left() - ROW_HEADER_WIDTH / 2.0, a1.bottom());
    send_event(&mut harness, egui::Event::PointerMoved(row_edge));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: row_edge,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let row_end = row_edge + Vec2::new(0.0, 16.0);
    send_event(&mut harness, egui::Event::PointerMoved(row_end));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: row_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = &harness.state().workspace.documents[&document_id];
    // Row headers have no resize edge, so the drag leaves the document unchanged.
    assert_eq!(document.revision, revision);
}

// Verifies double-click auto-fit measures the live sparse axis on the worker.
#[test]
fn header_double_click_auto_fits_without_editing_the_document() {
    let mut harness = grid_harness_with_step_dt(3, 3, 0.05);
    let (document_id, table_id, before_revision) = {
        let document = harness.state_mut().workspace.active_document_mut().unwrap();
        let table_id = document.active_table().unwrap().id;
        document
            .set_cell(
                table_id,
                CellAddress { row: 1, column: 0 },
                Some(Cell::text("a sparse column with a long value")),
            )
            .expect("the long value is stored");
        (document.id, table_id, document.revision)
    };
    harness.step();
    let a1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .rect();
    let edge = Pos2::new(a1.right() - 1.0, a1.top() - HEADER_HEIGHT / 2.0);
    for _ in 0..2 {
        send_event(&mut harness, egui::Event::PointerMoved(edge));
        send_event(
            &mut harness,
            egui::Event::PointerButton {
                pos: edge,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        );
        send_event(
            &mut harness,
            egui::Event::PointerButton {
                pos: edge,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        );
    }
    assert!(
        harness.ctx.input(|input| input
            .pointer
            .button_double_clicked(egui::PointerButton::Primary)),
        "the pointer batch is recognized as a primary double-click"
    );
    assert!(
        harness.state().pending_auto_fits.contains_key(&document_id),
        "the header double-click starts an auto-fit request"
    );
    let before_width = 72.0;
    for _ in 0..80 {
        harness.step();
        if harness.state().workspace.documents[&document_id]
            .view(table_id)
            .unwrap()
            .layout
            .column(0)
            .is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let document = &harness.state().workspace.documents[&document_id];
    let fitted = document
        .view(table_id)
        .unwrap()
        .layout
        .column(0)
        .unwrap_or_else(|| {
            panic!(
                "worker auto-fit result missing; pending={:?}, status={:?}",
                harness.state().pending_auto_fits.keys().collect::<Vec<_>>(),
                harness.state().status
            )
        });
    assert!(fitted.width.unwrap_or_default() > (before_width - 5.0) / 7.0);
    assert_eq!(document.revision, before_revision);
}

/// Keeps a header's resize strip from selecting the adjacent column.
#[test]
fn header_resize_strip_has_priority_over_adjacent_header_selection() {
    let mut harness = grid_harness(4, 4);
    let b1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("B1"))
        .next()
        .expect("B1 is visible")
        .rect();
    let point = Pos2::new(b1.left() + 1.0, b1.top() - HEADER_HEIGHT * 0.5);
    send_event(&mut harness, egui::Event::PointerMoved(point));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = harness.state().workspace.active_document().unwrap();
    let view = document.view(document.active_table().unwrap().id).unwrap();
    assert_eq!(view.selection, CellRange::single(CellAddress::default()));
}

/// Keeps the frozen header resize strip above a horizontally scrolled column.
#[test]
fn frozen_header_boundary_resize_owns_the_scroll_pane_hit_strip() {
    let mut harness = grid_harness(4, 40);
    let (document_id, table_id, start_width) = {
        let document = harness.state_mut().workspace.active_document_mut().unwrap();
        let table_id = document.active_table().unwrap().id;
        let start_width = {
            let view = document.view(table_id).unwrap();
            view.layout.column_width_pixels(0) as f32
        };
        let view = document.view_mut(table_id).unwrap();
        view.set_layout_value(
            LayoutTarget::Freeze,
            LayoutValue::Freeze(FrozenPanes {
                columns: 1,
                ..FrozenPanes::default()
            }),
        );
        view.scroll.x = 160.0;
        (document.id, table_id, start_width)
    };
    harness.step();
    let a1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("frozen A1 remains visible")
        .rect();
    let point = Pos2::new(a1.right() + 2.0, a1.top() - HEADER_HEIGHT * 0.5);
    send_event(&mut harness, egui::Event::PointerMoved(point));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let moved = point + Vec2::new(20.0, 0.0);
    send_event(&mut harness, egui::Event::PointerMoved(moved));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: moved,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = &harness.state().workspace.documents[&document_id];
    let view = document.view(table_id).unwrap();
    assert!(
        view.layout.column_width_pixels(0) as f32 > start_width,
        "the shared fixed and scroll pane strip resizes frozen column A"
    );
    assert_eq!(view.selection, CellRange::single(CellAddress::default()));
}

/// Waits until startup worker requests have been handled before another test request starts.
fn wait_for_worker_requests(harness: &mut Harness<'_, TexcelApp>, document_id: DocumentId) {
    for _ in 0..160 {
        let app = harness.state();
        let worker_is_idle = !app.pending_initial_calculations.contains_key(&document_id)
            && !app.pending_calculations.contains_key(&document_id)
            && !app.calculation_retries.contains(&document_id)
            && app.pending_markdown_displays.is_empty()
            && !app.pending_auto_fits.contains_key(&document_id)
            && !app.deferred_auto_fits.contains_key(&document_id);
        if worker_is_idle {
            return;
        }
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let app = harness.state();
    assert!(
        !app.pending_initial_calculations.contains_key(&document_id)
            && !app.pending_calculations.contains_key(&document_id)
            && !app.calculation_retries.contains(&document_id)
            && app.pending_markdown_displays.is_empty()
            && !app.pending_auto_fits.contains_key(&document_id)
            && !app.deferred_auto_fits.contains_key(&document_id),
        "worker requests settle before the next request: status={:?}, markdown={}, auto_fit={}, deferred_auto_fit={}",
        app.status,
        app.pending_markdown_displays.len(),
        app.pending_auto_fits.contains_key(&document_id),
        app.deferred_auto_fits.contains_key(&document_id),
    );
}

/// Measures a fresh formula result after its calculation root is published.
#[test]
fn formula_autofit_waits_for_the_visible_calculation_root() {
    let directory = crate::ui::tests::TestDirectory::new();
    let path = directory.0.join("autofit.md");
    std::fs::write(
        &path,
        "| Source | Result |\n| --- | --- |\n| A long calculated value that must fit | =A2 |\n",
    )
    .expect("the Markdown source is written");
    let mut harness = Harness::builder()
        .with_size([900.0, 620.0])
        .build_eframe(|creation| TexcelApp::new_with_settings_path(creation, None));
    let (document_id, token) = {
        let app = harness.state_mut();
        let document_id = app
            .start_path_load_for_queue(path)
            .unwrap_or_else(|error| {
                panic!("the Markdown load is admitted after startup work settles: {error:?}")
            })
            .expect("the Markdown load starts");
        (document_id, app.pending_markdown_loads[&document_id])
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let result = loop {
        let app = harness.state_mut();
        let _ = app.file_worker.poll_load_progress();
        if let Some(result) = app
            .file_worker
            .poll()
            .into_iter()
            .find(|result| result.token == token)
        {
            break result;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the Markdown load worker completes"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    assert!(!harness.state_mut().dispatch_file_result(result));
    let table_id = harness.state().workspace.documents[&document_id]
        .active_table()
        .unwrap()
        .id;
    assert!(
        harness
            .state()
            .pending_calculations
            .contains_key(&document_id)
    );
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .request_columns_auto_fit(&ctx, document_id, table_id, vec![1]);
    assert!(
        harness
            .state()
            .deferred_auto_fits
            .contains_key(&document_id)
    );

    for _ in 0..120 {
        harness.step();
        let document = &harness.state().workspace.documents[&document_id];
        let fresh_formula_root = harness
            .state()
            .calculation_snapshots
            .get(&document_id)
            .filter(|(revision, _)| *revision == document.calculation_revision)
            .and_then(|(_, root)| root.get(table_id, CellAddress { row: 1, column: 1 }))
            .is_some_and(|(status, value)| status == CalcStatus::Fresh && value.is_some());
        if !harness
            .state()
            .deferred_auto_fits
            .contains_key(&document_id)
            && !harness.state().pending_auto_fits.contains_key(&document_id)
            && document.view(table_id).unwrap().layout.column(1).is_some()
            && fresh_formula_root
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let document = &harness.state().workspace.documents[&document_id];
    let width = document
        .view(table_id)
        .unwrap()
        .layout
        .column_width_pixels(1);
    let calculation = document.calculation_result_for(table_id, CellAddress { row: 1, column: 1 });
    assert!(
        width > 180.0,
        "the fit uses the visible formula result: width={width}, calculation={calculation:?}, cells={:?}, root={:?}",
        document.tables[0].stored_cells().collect::<Vec<_>>(),
        harness
            .state()
            .calculation_snapshots
            .get(&document_id)
            .map(|(_, root)| (
                root.get(table_id, CellAddress { row: 1, column: 1 }),
                root.entries()
            ))
    );
}

/// Fits every column of the table in one background measurement and leaves later columns alone.
#[test]
fn autofit_all_columns_sets_each_table_column_width() {
    let mut harness = grid_harness(3, 3);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    wait_for_worker_requests(&mut harness, document_id);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .apply_layout_action(LayoutAction::AutoFitAllColumns, &ctx);
    assert!(harness.state().pending_auto_fits.contains_key(&document_id));
    wait_for_worker_requests(&mut harness, document_id);
    let layout = &harness.state().workspace.documents[&document_id]
        .view(table_id)
        .unwrap()
        .layout;
    for column in 0..3 {
        let width = layout.column(column).and_then(|column| column.width);
        assert!(
            width.is_some_and(|width| width
                < crate::document::column_width_units_for_pixels(
                    crate::document::DEFAULT_COLUMN_WIDTH_PIXELS,
                    harness.state().grid_character_width
                )),
            "column {column} fits its short values: {width:?}"
        );
    }
    assert_eq!(layout.column(3).and_then(|column| column.width), None);
}

/// Drops a deferred measurement when the user changes the same local dimension.
#[test]
fn deferred_autofit_does_not_overwrite_a_manual_layout_change() {
    let mut harness = grid_harness(3, 3);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    let ctx = harness.ctx.clone();
    {
        let app = harness.state_mut();
        let revision = app.workspace.documents[&document_id].revision;
        let token = app.next_job_token(document_id, revision);
        app.pending_calculations.insert(document_id, token);
        app.request_columns_auto_fit(&ctx, document_id, table_id, vec![0]);
    }
    assert!(
        harness
            .state()
            .deferred_auto_fits
            .contains_key(&document_id)
    );
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .view_mut(table_id)
        .unwrap()
        .set_layout_value(
            LayoutTarget::Column(0),
            LayoutValue::Column(Some(ColumnLayout { width: Some(20.0) })),
        );
    harness
        .state_mut()
        .pending_calculations
        .remove(&document_id);
    harness.state_mut().start_ready_auto_fits(&ctx);
    let app = harness.state();
    assert!(!app.deferred_auto_fits.contains_key(&document_id));
    assert!(!app.pending_auto_fits.contains_key(&document_id));
    assert_eq!(
        app.workspace.documents[&document_id]
            .view(table_id)
            .unwrap()
            .layout
            .column(0)
            .and_then(|column| column.width),
        Some(20.0)
    );
}

/// Removes a deferred measurement when its calculation request is canceled.
#[test]
fn canceled_calculation_discards_deferred_autofit() {
    let mut harness = grid_harness(3, 3);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    let ctx = harness.ctx.clone();
    {
        let app = harness.state_mut();
        app.clear_calculation_jobs_for_reset(document_id);
        let revision = app.workspace.documents[&document_id].revision;
        let token = app.next_job_token(document_id, revision);
        app.pending_calculations.insert(document_id, token);
        app.request_columns_auto_fit(&ctx, document_id, table_id, vec![0]);
        assert!(app.deferred_auto_fits.contains_key(&document_id));
        app.cancel_calculation(document_id);
        assert!(!app.deferred_auto_fits.contains_key(&document_id));
    }
}

/// Clears active and deferred measurements when the shared worker has stopped.
#[test]
fn stopped_file_worker_ends_all_auto_fit_requests() {
    let mut harness = grid_harness(3, 3);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    wait_for_worker_requests(&mut harness, document_id);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .request_columns_auto_fit(&ctx, document_id, table_id, vec![0]);
    assert!(harness.state().pending_auto_fits.contains_key(&document_id));

    let revision = harness.state().workspace.documents[&document_id].revision;
    harness.state_mut().pending_calculations.insert(
        document_id,
        JobToken {
            document_id,
            revision,
            job_id: u64::MAX,
        },
    );
    harness
        .state_mut()
        .request_columns_auto_fit(&ctx, document_id, table_id, vec![1]);
    assert!(
        harness
            .state()
            .deferred_auto_fits
            .contains_key(&document_id)
    );
    harness.state_mut().file_worker = crate::file_worker::test_support::stopped_worker();
    harness.state_mut().process_file_results();
    harness
        .state_mut()
        .pending_calculations
        .remove(&document_id);
    assert!(harness.state().deferred_auto_fits.is_empty());
    assert!(harness.state().pending_auto_fits.is_empty());
    assert_eq!(
        harness.state().status.as_ref().map(Message::key),
        Some("status-file-worker-stopped")
    );
}

// Verifies that range cycling and editing keep the active cell inside the rectangle.
#[test]
fn range_navigation_and_f2_enter_preserve_the_primary_rectangle() {
    let mut harness = grid_harness(6, 2);
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("the grid exposes a cell")
        .focus();
    harness.step();

    let mut shift = egui::Modifiers::NONE;
    shift.shift = true;
    send_event(&mut harness, key_event(Key::ArrowDown, shift));
    send_event(&mut harness, key_event(Key::ArrowDown, shift));
    let document = harness.state().workspace.active_document().unwrap();
    let table_id = document.active_table().unwrap().id;
    let view = document.view(table_id).unwrap();
    let range = CellRange {
        anchor: CellAddress { row: 0, column: 0 },
        head: CellAddress { row: 2, column: 0 },
    };
    assert_eq!(view.selection, range);
    assert_eq!(view.active_cell(), range.anchor);

    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert_eq!(view.selection, range);
    assert_eq!(view.active_cell(), CellAddress { row: 1, column: 0 });

    send_event(&mut harness, key_event(Key::F2, egui::Modifiers::NONE));
    assert!(harness.state().edit.is_editing());
    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert!(!harness.state().edit.is_editing());
    assert_eq!(view.selection, range);
    assert_eq!(view.active_cell(), CellAddress { row: 2, column: 0 });
}

// Verifies that Page navigation uses the drawn body's exact pixel extent.
#[test]
fn page_navigation_uses_viewport_prefix_geometry_and_shift_keeps_active_cell() {
    let mut harness = grid_harness(120, 2);
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("the grid exposes a cell")
        .focus();
    harness.step();

    let expected = {
        let app = harness.state();
        let document = app.workspace.active_document().unwrap();
        let table = document.active_table().unwrap();
        app.grid_row_layouts[&(document.id, table.id)].row_at_position(app.grid_page_extent.y)
    };
    send_event(
        &mut harness,
        key_event(Key::PageDown, egui::Modifiers::NONE),
    );
    let document = harness.state().workspace.active_document().unwrap();
    let table_id = document.active_table().unwrap().id;
    let view = document.view(table_id).unwrap();
    assert_eq!(view.active_cell().row, expected);
    let active_before_shift = view.active_cell();
    let mut shift = egui::Modifiers::NONE;
    shift.shift = true;
    send_event(&mut harness, key_event(Key::PageDown, shift));
    harness.step();
    harness.step();
    harness.step();
    let document = harness.state().workspace.active_document().unwrap();
    let view = document.view(table_id).unwrap();
    assert_eq!(view.active_cell(), active_before_shift);
    assert_eq!(view.selection.anchor, active_before_shift);
    assert!(view.selection.head.row > active_before_shift.row);
    let layout = view.layout.as_ref();
    let row_layout = &harness.state().grid_row_layouts[&(document.id, table_id)];
    let frozen_height = row_layout.prefix_height(layout.frozen().rows);
    let endpoint_top = row_layout.prefix_height(view.selection.head.row);
    let endpoint_bottom = endpoint_top + row_layout.row_height(view.selection.head.row);
    let scrollable_body_top = frozen_height + view.scroll.y;
    let scrollable_body_bottom = scrollable_body_top + harness.state().grid_page_extent.y;
    assert!(endpoint_top >= scrollable_body_top);
    assert!(endpoint_bottom <= scrollable_body_bottom);

    let first_extended_head = view.selection.head;
    send_event(&mut harness, key_event(Key::PageDown, shift));
    harness.step();
    harness.step();
    harness.step();
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert!(view.selection.head.row > first_extended_head.row);
    assert_eq!(view.active_cell(), active_before_shift);
    assert!(harness.state().grid_focused);
    let focus_owner = harness
        .state()
        .grid_keyboard_owner
        .expect("the visible selection head owns grid keyboard input");
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(focus_owner)
    );

    let range_after_scroll = view.selection;
    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert_eq!(view.selection, range_after_scroll);
    assert_eq!(view.active_cell().row, active_before_shift.row + 1);
}

// Verifies startup and dialog close return keyboard focus to the active grid cell.
#[test]
fn startup_and_search_close_restore_grid_keyboard_focus() {
    let mut harness = grid_harness(4, 2);
    let document_id = harness.state().workspace.active_document().unwrap().id;
    assert!(harness.state().grid_focused);
    let initial_focus = harness.ctx.memory(|memory| memory.focused());
    assert!(initial_focus.is_some());

    harness
        .state_mut()
        .start_search_dialog(SearchDialogKind::Find);
    harness.step();
    let search_field = Id::unique(egui::IdSalt::new(("search_query", document_id)));
    assert_eq!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(search_field)
    );

    // Escape and the window's close button both close it this way.
    harness.state_mut().close_search_dialog();
    harness.step();
    assert!(harness.state().search_dialog.is_none());
    harness.step();
    assert!(harness.state().grid_focused);
    assert_ne!(
        harness.ctx.memory(|memory| memory.focused()),
        Some(search_field)
    );
}

// Verify that startup grid text can be entered and committed without a pointer click.
#[test]
fn startup_grid_accepts_text_and_enter_without_a_click() {
    let mut harness = Harness::builder()
        .with_size([900.0, 620.0])
        .build_eframe(|creation| TexcelApp::new_with_settings_path(creation, None));
    harness.step();

    let (document_id, table_id) = {
        let document = harness
            .state()
            .workspace
            .active_document()
            .expect("the startup document is active");
        (
            document.id,
            document
                .active_table()
                .expect("the startup table is active")
                .id,
        )
    };
    assert!(harness.state().grid_focused);
    assert_eq!(
        harness.state().workspace.documents[&document_id]
            .view(table_id)
            .unwrap()
            .active_cell(),
        CellAddress::default()
    );
    let original_revision = harness.state().workspace.documents[&document_id].revision;

    harness.event(egui::Event::Text("typed at launch".to_owned()));
    harness.step();
    assert!(harness.state().edit.is_editing());
    assert_eq!(harness.state().edit.buffer, "typed at launch");
    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));

    let document = &harness.state().workspace.documents[&document_id];
    assert!(!harness.state().edit.is_editing());
    assert!(document.revision > original_revision);
    assert_eq!(
        document.tables[0]
            .cell(CellAddress::default())
            .map(|cell| &cell.input),
        Some(&CellInput::Text("typed at launch".to_owned()))
    );
}

// Verifies whole-axis shortcuts and Backspace use the shared clear command.
#[test]
fn axis_shortcuts_keep_active_cell_and_backspace_clears_selected_cells() {
    let mut harness = grid_harness(3, 2);
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .focus();
    harness.step();

    let mut control = egui::Modifiers::NONE;
    control.ctrl = true;
    send_event(&mut harness, key_event(Key::Space, control));
    let table_id = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .active_table()
        .unwrap()
        .id;
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert_eq!(
        view.selection.normalized(),
        (
            CellAddress::default(),
            CellAddress {
                row: MAX_ROWS - 1,
                column: 0,
            }
        )
    );
    assert_eq!(view.active_cell(), CellAddress::default());

    let mut shift = egui::Modifiers::NONE;
    shift.shift = true;
    send_event(&mut harness, key_event(Key::Space, shift));
    let view = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(table_id)
        .unwrap();
    assert_eq!(
        view.selection.normalized(),
        (
            CellAddress::default(),
            CellAddress {
                row: 0,
                column: MAX_COLUMNS - 1,
            }
        )
    );
    send_event(
        &mut harness,
        key_event(Key::Backspace, egui::Modifiers::NONE),
    );
    let table = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .active_table()
        .unwrap();
    assert_eq!(
        table.cell(CellAddress::default()).unwrap().input,
        CellInput::Empty
    );
    assert_eq!(
        table.cell(CellAddress { row: 0, column: 1 }).unwrap().input,
        CellInput::Empty
    );
    assert!(table.cell(CellAddress { row: 1, column: 0 }).is_some());

    let mut command = egui::Modifiers::NONE;
    command.command = true;
    command.ctrl = !harness.ctx.os().is_mac();
    command.mac_cmd = harness.ctx.os().is_mac();
    send_event(&mut harness, key_event(Key::Z, command));
    let table = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .active_table()
        .unwrap();
    assert!(matches!(
        table.cell(CellAddress::default()).unwrap().input,
        CellInput::Text(_)
    ));
    assert!(matches!(
        table.cell(CellAddress { row: 0, column: 1 }).unwrap().input,
        CellInput::Text(_)
    ));
}

// Verifies repeated Cmd/Ctrl+Arrow keys leave each sparse data region.
#[test]
fn command_arrow_advances_from_region_edges_to_next_region_and_sheet_edge() {
    let mut harness = grid_harness(8, 1);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    let empty_rows = [2, 3, 5, 6, 7]
        .into_iter()
        .map(|row| (CellAddress { row, column: 0 }, None))
        .collect();
    harness
        .state_mut()
        .workspace
        .documents
        .get_mut(&document_id)
        .unwrap()
        .set_cells(table_id, empty_rows)
        .expect("the fixture clears rows outside the two data regions");
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .focus();
    harness.step();
    let mut command = egui::Modifiers::NONE;
    command.command = true;
    command.ctrl = !harness.ctx.os().is_mac();
    command.mac_cmd = harness.ctx.os().is_mac();

    for expected_row in [1, 4, MAX_ROWS - 1] {
        send_event(&mut harness, key_event(Key::ArrowDown, command));
        let document = harness.state().workspace.active_document().unwrap();
        assert_eq!(
            document.view(table_id).unwrap().active_cell(),
            CellAddress {
                row: expected_row,
                column: 0,
            }
        );
    }
    for expected_row in [4, 1, 0] {
        send_event(&mut harness, key_event(Key::ArrowUp, command));
        let document = harness.state().workspace.active_document().unwrap();
        assert_eq!(
            document.view(table_id).unwrap().active_cell(),
            CellAddress {
                row: expected_row,
                column: 0,
            }
        );
    }
}

// Verifies the Space shortcut consumes only its own text event.
#[test]
fn shift_space_does_not_replace_the_row_selection_with_text() {
    let mut harness = grid_harness(3, 2);
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .focus();
    harness.step();

    let mut shift = egui::Modifiers::NONE;
    shift.shift = true;
    send_input_batch(
        &mut harness,
        [
            key_event(Key::Space, shift),
            egui::Event::Text(" ".to_owned()),
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
        ],
    );

    let document = harness.state().workspace.active_document().unwrap();
    let table = document.active_table().unwrap();
    let view = document.view(table.id).unwrap();
    assert_eq!(
        view.selection.normalized(),
        (
            CellAddress::default(),
            CellAddress {
                row: 0,
                column: MAX_COLUMNS - 1,
            }
        )
    );
    assert!(!harness.state().edit.is_editing());
    assert_eq!(
        table.cell(CellAddress::default()).unwrap().input,
        CellInput::Text("1:1".to_owned())
    );

    send_event(&mut harness, key_event(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        harness
            .state()
            .workspace
            .active_document()
            .unwrap()
            .active_table()
            .unwrap()
            .cell(CellAddress::default())
            .unwrap()
            .input,
        CellInput::Text("1:1".to_owned())
    );

    let mut shift = egui::Modifiers::NONE;
    shift.shift = true;
    send_input_batch(
        &mut harness,
        [
            egui::Event::ModifiersChanged(shift),
            key_event(Key::Space, shift),
            egui::Event::Text(" ".to_owned()),
            egui::Event::Text("x".to_owned()),
        ],
    );
    assert_eq!(harness.state().edit.buffer, "x");
    send_event(&mut harness, key_event(Key::Escape, egui::Modifiers::NONE));
    assert_eq!(
        harness
            .state()
            .workspace
            .active_document()
            .unwrap()
            .active_table()
            .unwrap()
            .cell(CellAddress { row: 0, column: 1 })
            .unwrap()
            .input,
        CellInput::Text("1:2".to_owned())
    );
}

// Verifies an actual secondary click opens the cell context menu.
#[test]
fn cell_context_menu_opens_for_the_clicked_cell() {
    let mut harness = grid_harness(3, 3);
    let (document_id, table_id) = {
        let document = harness.state().workspace.active_document().unwrap();
        (document.id, document.active_table().unwrap().id)
    };
    let popup_ids = harness
        .state()
        .accesskit_table_tokens
        .get(&(document_id, table_id))
        .copied()
        .into_iter()
        .flat_map(|token| {
            (0..4).filter_map(move |segment| {
                grid_accessibility::grid_accesskit_cell_id(
                    token,
                    CellAddress { row: 1, column: 1 },
                    segment,
                )
                .map(|widget| widget.with("popup"))
            })
        })
        .collect::<Vec<_>>();
    harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("B2"))
        .next()
        .expect("B2 is visible")
        .click_secondary();
    harness.step();

    assert!(
        popup_ids
            .iter()
            .any(|id| egui::Popup::is_id_open(&harness.ctx, *id))
    );
}

// Verifies focus loss ends a range drag even when no pointer release arrives.
#[test]
fn window_focus_loss_cancels_a_range_drag() {
    let mut harness = grid_harness(4, 4);
    let first = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("B2"))
        .next()
        .expect("B2 is visible")
        .rect()
        .center();
    let first_target = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("C3"))
        .next()
        .expect("C3 is visible")
        .rect()
        .center();
    let lost_release_target = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("D4"))
        .next()
        .expect("D4 is visible")
        .rect()
        .center();

    send_event(&mut harness, egui::Event::PointerMoved(first));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(&mut harness, egui::Event::PointerMoved(first_target));
    assert!(harness.state().grid_selection_drag.is_some());
    let selection_at_focus_loss = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(
            harness
                .state()
                .workspace
                .active_document()
                .unwrap()
                .active_table()
                .unwrap()
                .id,
        )
        .unwrap()
        .selection;

    send_event(&mut harness, egui::Event::WindowFocused(false));
    assert!(harness.state().grid_selection_drag.is_none());
    send_event(&mut harness, egui::Event::PointerMoved(lost_release_target));

    let document = harness.state().workspace.active_document().unwrap();
    let view = document.view(document.active_table().unwrap().id).unwrap();
    assert_eq!(view.selection, selection_at_focus_loss);
}

// Verifies a real cell drag selects its endpoint and an outside start cannot be clamped in.
#[test]
fn pointer_drag_selects_cells_and_rejects_an_outside_start() {
    let mut harness = grid_harness(4, 4);
    let first = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .rect()
        .center();
    let target = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("C3"))
        .next()
        .expect("C3 is visible")
        .rect()
        .center();
    let initial = harness
        .state()
        .workspace
        .active_document()
        .unwrap()
        .view(
            harness
                .state()
                .workspace
                .active_document()
                .unwrap()
                .active_table()
                .unwrap()
                .id,
        )
        .unwrap()
        .selection;

    send_event(&mut harness, egui::Event::PointerMoved(first));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(&mut harness, egui::Event::PointerMoved(target));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = harness.state().workspace.active_document().unwrap();
    assert_eq!(
        document
            .view(document.active_table().unwrap().id)
            .unwrap()
            .selection,
        initial
    );

    send_event(&mut harness, egui::Event::PointerMoved(first));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(&mut harness, egui::Event::PointerGone);
    assert!(harness.state().grid_selection_drag.is_none());

    // A press on the row numbers is a header drag: it selects whole rows, not a cell range.
    let outside = Pos2::new(16.0, target.y);
    send_event(&mut harness, egui::Event::PointerMoved(outside));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(&mut harness, egui::Event::PointerMoved(target));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = harness.state().workspace.active_document().unwrap();
    let view = document.view(document.active_table().unwrap().id).unwrap();
    let (start, end) = view.selection.normalized();
    assert_eq!(
        (start.column, end.column),
        (0, MAX_COLUMNS - 1),
        "the header drag selects whole rows"
    );
    assert!(harness.state().grid_selection_drag.is_none());

    send_event(&mut harness, egui::Event::PointerMoved(first));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    send_event(&mut harness, egui::Event::PointerMoved(target));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let document = harness.state().workspace.active_document().unwrap();
    let view = document.view(document.active_table().unwrap().id).unwrap();
    assert_eq!(
        view.selection,
        CellRange {
            anchor: CellAddress { row: 0, column: 0 },
            head: CellAddress { row: 2, column: 2 },
        }
    );
    assert_eq!(view.active_cell(), CellAddress { row: 0, column: 0 });
}

/// Returns one visible cell's width in physical pixels.
fn cell_physical_width(harness: &Harness<'_, TexcelApp>, label: &str) -> f32 {
    let rect = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains(label))
        .next()
        .unwrap_or_else(|| panic!("{label} is visible"))
        .rect();
    rect.width() * harness.ctx.pixels_per_point()
}

/// Sheet zoom and the sheet text size resize the grid, while the UI scale stays.
#[test]
fn sheet_zoom_and_sheet_text_size_scale_only_the_sheet() {
    let mut harness = grid_harness(3, 3);
    let base = cell_physical_width(&harness, "B2");

    harness.state_mut().set_sheet_zoom(2.0);
    harness.run_steps(3);
    let zoomed = cell_physical_width(&harness, "B2");
    assert!(
        (zoomed / base - 2.0).abs() < 0.05,
        "200% doubles the cell: {base} -> {zoomed}"
    );
    let stored = {
        let document = harness.state().workspace.active_document().unwrap();
        let table = document.active_table().unwrap();
        document.view(table.id).unwrap().layout.column(1)
    };
    assert_eq!(stored, None, "zooming stores no column width");

    harness.state_mut().set_sheet_zoom(1.0);
    let ctx = harness.ctx.clone();
    let larger = crate::settings::default_sheet_font_points() * 1.5;
    let live = crate::settings::SheetFontChoice {
        points: larger,
        ..crate::settings::SheetFontChoice::default()
    };
    let source = harness.state().source_font.clone();
    harness.state_mut().set_sheet_fonts(&ctx, live, source);
    harness.run_steps(3);
    assert!(
        (harness.ctx.zoom_factor() - ui_zoom()).abs() < 0.001,
        "the sheet text size keeps the UI scale"
    );
    let after_sheet_size = cell_physical_width(&harness, "B2");
    assert!(
        (after_sheet_size / base - 1.5).abs() < 0.05,
        "1.5 times the sheet text size widens the cell as much: {base} -> {after_sheet_size}"
    );
    assert_eq!(
        harness.state().sheet_zoom.0,
        1.0,
        "the sheet text size is not the zoom"
    );
}

#[test]
/// Draws the edge of frozen rows and columns as a black line, as Excel does.
fn frozen_pane_edges_are_drawn_in_black() {
    let mut harness = grid_harness(4, 40);
    harness.ctx.set_theme(egui::Theme::Light);
    {
        let document = harness.state_mut().workspace.active_document_mut().unwrap();
        let table_id = document.active_table().unwrap().id;
        let view = document.view_mut(table_id).unwrap();
        view.set_layout_value(
            LayoutTarget::Freeze,
            LayoutValue::Freeze(FrozenPanes {
                rows: 1,
                columns: 1,
            }),
        );
    }
    harness.run_steps(2);
    let black_lines = harness
        .output()
        .shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } => {
                stroke.color == egui::Color32::BLACK
                    && (points[0].x == points[1].x || points[0].y == points[1].y)
            }
            _ => false,
        })
        .count();
    assert_eq!(black_lines, 2, "one vertical and one horizontal edge");
}

/// Selects columns B through D as whole columns.
fn select_whole_columns_b_to_d(harness: &mut Harness<'_, TexcelApp>) -> (DocumentId, TableId) {
    let document = harness.state_mut().workspace.active_document_mut().unwrap();
    let table_id = document.active_table().unwrap().id;
    document
        .view_mut(table_id)
        .unwrap()
        .set_selection(CellRange {
            anchor: CellAddress { row: 0, column: 1 },
            head: CellAddress {
                row: MAX_ROWS - 1,
                column: 3,
            },
        });
    (document.id, table_id)
}

// Resizes every selected whole column when one of their header edges is dragged.
#[test]
fn dragging_a_selected_column_edge_resizes_every_selected_column() {
    let mut harness = grid_harness(4, 6);
    let (document_id, table_id) = select_whole_columns_b_to_d(&mut harness);
    harness.step();
    let (start_width, untouched_width) = {
        let layout = &harness.state().workspace.documents[&document_id]
            .view(table_id)
            .unwrap()
            .layout;
        (layout.column_width_pixels(2), layout.column_width_pixels(4))
    };
    let c1 = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("C1"))
        .next()
        .expect("C1 is visible")
        .rect();
    let point = Pos2::new(c1.right() - 1.0, c1.top() - HEADER_HEIGHT * 0.5);
    send_event(&mut harness, egui::Event::PointerMoved(point));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let moved = point + Vec2::new(60.0, 0.0);
    send_event(&mut harness, egui::Event::PointerMoved(moved));
    send_event(
        &mut harness,
        egui::Event::PointerButton {
            pos: moved,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    );
    let layout = &harness.state().workspace.documents[&document_id]
        .view(table_id)
        .unwrap()
        .layout;
    let widths = (1..=3)
        .map(|column| layout.column_width_pixels(column))
        .collect::<Vec<_>>();
    assert!(widths[1] > start_width, "the dragged column C grows");
    assert!(
        widths.iter().all(|width| *width == widths[1]),
        "B through D match: {widths:?}"
    );
    assert_eq!(
        layout.column_width_pixels(4),
        untouched_width,
        "E is not selected"
    );
}

// Applies a header edge action to the selected whole columns, or to the one column otherwise.
#[test]
fn header_edge_actions_cover_the_selected_whole_columns() {
    let mut harness = grid_harness(4, 6);
    let (document_id, table_id) = select_whole_columns_b_to_d(&mut harness);
    let app = harness.state();
    assert_eq!(
        app.header_action_columns(document_id, table_id, 2),
        [1, 2, 3]
    );
    assert_eq!(app.header_action_columns(document_id, table_id, 4), [4]);

    // The whole sheet stops at the table's used columns.
    let document = harness.state_mut().workspace.active_document_mut().unwrap();
    document
        .view_mut(table_id)
        .unwrap()
        .set_selection(CellRange {
            anchor: CellAddress::default(),
            head: CellAddress {
                row: MAX_ROWS - 1,
                column: MAX_COLUMNS - 1,
            },
        });
    let last = document
        .tables
        .iter()
        .find(|table| table.id == table_id)
        .unwrap()
        .extent_end()
        .column;
    let columns = harness
        .state()
        .header_action_columns(document_id, table_id, 0);
    assert_eq!(columns, (0..=last).collect::<Vec<_>>());
}

#[test]
// Paints the selection outline after every cell. The outline reaches a little past the
// selected cell, and a cell painted after it covered that part: on Windows rows whose edge
// falls between two device pixels, the bottom line lost one pixel.
fn selection_outline_is_painted_over_every_cell() {
    let mut harness = grid_harness(6, 4);
    {
        let document = harness.state_mut().workspace.active_document_mut().unwrap();
        let table_id = document.active_table;
        document
            .view_mut(table_id)
            .unwrap()
            .set_selection(CellRange::single(CellAddress { row: 1, column: 1 }));
    }
    harness.step();
    harness.step();
    let palette = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals);
    let shapes = &harness.output().shapes;
    let first_outline = shapes
        .iter()
        .position(|clipped| {
            matches!(&clipped.shape, egui::epaint::Shape::Rect(rect)
                if rect.fill == palette.selection)
        })
        .expect("the selected cell has an outline");
    // Cells are filled within the sheet pane, inside the outline's clip (which also reaches
    // over the headers); scroll bars lie outside it.
    let pane = shapes[first_outline].clip_rect;
    let last_cell_fill = shapes
        .iter()
        .rposition(|clipped| {
            pane.contains_rect(clipped.clip_rect)
                && matches!(&clipped.shape, egui::epaint::Shape::Rect(rect)
                    if rect.fill == palette.background)
        })
        .expect("cells are filled");
    assert!(
        first_outline > last_cell_fill,
        "the outline ({first_outline}) comes after the last cell fill ({last_cell_fill})"
    );
}

#[test]
// The frame of A1 lies across the boundary with the row and column headers. It is painted in
// front of them, as in Excel, instead of being cut to a thinner line along those two sides.
fn selection_frame_of_a1_reaches_over_the_headers() {
    let mut harness = grid_harness(6, 4);
    harness.step();
    harness.step();
    let palette = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals);
    let cell = harness
        .query_all(By::new().role(egui::Role::GridCell).label_contains("A1"))
        .next()
        .expect("A1 is visible")
        .rect();
    let bands = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Rect(rect) if rect.fill == palette.selection => {
                Some((rect.rect, clipped.clip_rect))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let (top, top_clip) = bands
        .iter()
        .find(|(band, _)| band.height() < band.width())
        .copied()
        .expect("A1 has a top frame line");
    let (left, left_clip) = bands
        .iter()
        .find(|(band, _)| band.width() < band.height())
        .copied()
        .expect("A1 has a left frame line");
    assert!(
        top.top() < cell.top() && top_clip.contains_rect(top),
        "{top:?} in {top_clip:?}"
    );
    assert!(
        left.left() < cell.left() && left_clip.contains_rect(left),
        "{left:?} in {left_clip:?}"
    );
}

#[test]
#[ignore = "renders with the GPU"]
// At 125% display scaling every other row edge falls between two device pixels. The bottom
// line of the selection outline on those rows used to be one pixel thinner than the top.
fn selection_outline_keeps_its_thickness_on_every_row_at_125_percent() {
    let mut harness = Harness::builder()
        .with_size([900.0, 620.0])
        .with_pixels_per_point(1.25)
        .build_eframe(|creation| TexcelApp::new_with_settings_path(creation, None));
    install_test_markdown_grid(harness.state_mut(), 12, 4, "Grid interaction");
    harness.step();
    for row in 1..9 {
        {
            let document = harness.state_mut().workspace.active_document_mut().unwrap();
            let table_id = document.active_table;
            document
                .view_mut(table_id)
                .unwrap()
                .set_selection(CellRange::single(CellAddress { row, column: 1 }));
        }
        harness.step();
        harness.step();
        let palette = GridThemePalette::from_visuals(&harness.ctx.global_style().visuals);
        let outline = palette.selection;
        let top_left = harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Rect(rect) if rect.fill == outline => Some(rect.rect.min),
                _ => None,
            })
            .expect("the selected cell has an outline");
        let image = harness.render().expect("the grid renders");
        // Measure the outline lines down a pixel column through the middle of the cell.
        let x = ((top_left.x + 40.0) * 1.25) as u32;
        let mut lines = Vec::new();
        let mut run = 0;
        for y in 0..image.height() {
            let pixel = image.get_pixel(x, y);
            let near =
                |channel: u8, target: u8| (i32::from(channel) - i32::from(target)).abs() < 60;
            if near(pixel[0], outline.r())
                && near(pixel[1], outline.g())
                && near(pixel[2], outline.b())
            {
                run += 1;
            } else if run > 0 {
                lines.push(run);
                run = 0;
            }
        }
        assert_eq!(
            lines.len(),
            2,
            "row {row}: a top and a bottom line: {lines:?}"
        );
        assert_eq!(
            lines[0], lines[1],
            "row {row}: both lines are equally thick: {lines:?}"
        );
    }
}
