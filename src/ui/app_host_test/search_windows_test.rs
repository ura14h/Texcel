use super::*;

/// Opens a Markdown file whose table holds `word` at `address` (other cells hold "x").
fn write_table(directory: &Path, name: &str, word: &str, address: CellAddress) -> PathBuf {
    let mut text = String::from("| h1 | h2 | h3 |\n| --- | --- | --- |\n");
    for row in 1..4 {
        let cells = (0..3)
            .map(|column| {
                if (CellAddress { row, column }) == address {
                    word
                } else {
                    "x"
                }
            })
            .collect::<Vec<_>>();
        text.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    let path = directory.join(name);
    fs::write(&path, text).expect("write a fixture");
    fs::canonicalize(path).expect("canonicalize the fixture")
}

/// Runs `run` with one document window's own state, as that window's pass would.
fn in_window<R>(
    harness: &Harness<'_, TexcelAppHost>,
    document_id: DocumentId,
    run: impl FnOnce(&mut TexcelApp) -> R,
) -> R {
    with_host(harness.state().id, |host| {
        let viewport = host.document_viewports[&document_id];
        host.app.with_window_state(viewport, Some(document_id), run)
    })
}

#[test]
/// Two document windows each search with their own window at the same time. Each result
/// reaches the window of its own document and moves that document's selection only, and a
/// window's search survives the root taking its document over.
fn each_document_window_searches_on_its_own() {
    let directory = crate::ui::tests::TestDirectory::new();
    let alpha_path = write_table(
        &directory.0,
        "alpha.md",
        "alpha",
        CellAddress { row: 1, column: 1 },
    );
    let bravo_path = write_table(
        &directory.0,
        "bravo.md",
        "bravo",
        CellAddress { row: 3, column: 2 },
    );
    let settings_path = directory.0.join("settings.json");
    let mut harness = Harness::builder()
        .with_size([1000.0, 700.0])
        .allow_missing_glyphs()
        .build_eframe(move |creation| {
            creation.egui_ctx.set_embed_viewports(false);
            let app = TexcelApp::new_with_settings_path(creation, Some(settings_path));
            TexcelAppHost::new(app, creation.egui_ctx.viewport_id())
        });
    harness.step();
    let alpha = open_in_host(&mut harness, &alpha_path);
    let bravo = open_in_host(&mut harness, &bravo_path);
    for (document_id, word) in [(alpha, "alpha"), (bravo, "bravo")] {
        in_window(&harness, document_id, |app| {
            app.start_search_dialog(SearchDialogKind::Find);
            app.search_dialog.as_mut().unwrap().query = word.to_owned();
            app.run_search_step(SearchStep::Next);
        });
    }
    with_host(harness.state().id, |host| {
        assert_eq!(host.app.pending_searches.len(), 2, "both searches run");
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while with_host(harness.state().id, |host| {
        !host.app.pending_searches.is_empty()
    }) {
        assert!(Instant::now() < deadline, "both searches finish");
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }

    for (document_id, word, expected) in [
        (alpha, "alpha", CellAddress { row: 1, column: 1 }),
        (bravo, "bravo", CellAddress { row: 3, column: 2 }),
    ] {
        let (query, results_for, current, active) = in_window(&harness, document_id, |app| {
            let dialog = app
                .search_dialog
                .as_ref()
                .expect("the window keeps its search");
            let document = &app.workspace.documents[&document_id];
            (
                dialog.query.clone(),
                dialog
                    .results
                    .as_ref()
                    .map(|results| results.key.document_id),
                dialog.current,
                document.view(document.active_table).unwrap().active_cell(),
            )
        });
        assert_eq!(query, word);
        assert_eq!(results_for, Some(document_id), "{word}: its own results");
        assert_eq!(current, Some(0));
        assert_eq!(active, expected, "{word}: its own selection moved");
    }

    // Each window draws its own search window, the child window in its own pass.
    let title = crate::i18n::context_text(&harness.ctx, "dialog-find-title");
    // A new egui window measures itself in its first frame and shows from the next.
    host_window_frame(&mut harness, bravo, []);
    let bravo_frame = host_window_frame(&mut harness, bravo, []);
    assert!(
        bravo_frame.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::epaint::Shape::Text(shape) if shape.galley.job.text == title
        )),
        "bravo's window shows its search window"
    );

    // The root takes bravo over when alpha closes; bravo's search goes with its window.
    let root = with_host(harness.state().id, |host| {
        assert_eq!(host.root_document, Some(alpha));
        host.root_viewport
    });
    in_window(&harness, alpha, |app| app.request_close_document(alpha));
    harness.run_steps(3);
    with_host(harness.state().id, |host| {
        assert_eq!(host.root_document, Some(bravo));
        let query = host.app.with_window_state(root, Some(bravo), |app| {
            app.search_dialog
                .as_ref()
                .map(|dialog| dialog.query.clone())
        });
        assert_eq!(query.as_deref(), Some("bravo"));
    });
}
