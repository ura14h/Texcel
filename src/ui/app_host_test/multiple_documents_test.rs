use super::*;

#[test]
// Routes edits and saves to all three document windows by their real IDs.
fn three_document_host_keeps_each_edit_and_save_with_its_file() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let diagnostics = host_id_clash_texts(&harness);
    assert!(
        diagnostics.is_empty(),
        "window widgets have unique IDs: {diagnostics:?}"
    );
    let document_ids = host_document_ids(&harness, &paths);

    for ((document_id, path), value) in
        document_ids
            .into_iter()
            .zip(&paths)
            .zip(["North edited", "South edited", "West edited"])
    {
        type_and_save_in_host_window(&mut harness, document_id, value, path);
    }

    assert_eq!(host_document_ids(&harness, &paths), document_ids);
    close_host_window(&mut harness, document_ids[1]);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.step();
        if !with_host(harness.state().id, |host| {
            host.app.workspace.documents.contains_key(&document_ids[1])
        }) {
            break;
        }
        assert!(Instant::now() < deadline, "the clean child window closes");
    }
    with_host(harness.state().id, |host| {
        assert_eq!(host.app.workspace.documents.len(), 2);
        assert!(!host.app.file_backings.contains_key(&document_ids[1]));
    });
}

/// Keeps an unfinished edit in its window when the user edits and saves another file.
#[test]
fn saving_another_window_preserves_the_first_draft_and_file() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let [first, second, _] = host_document_ids(&harness, &paths);
    let original = fs::read(&paths[0]).expect("read the first document before editing");

    click_host_cell(&mut harness, first);
    host_window_frame(
        &mut harness,
        first,
        [egui::Event::Text("Draft in north".into())],
    );
    host_window_frame(&mut harness, first, [egui::Event::WindowFocused(false)]);
    type_and_save_in_host_window(&mut harness, second, "Saved in south", &paths[1]);
    assert_eq!(fs::read(&paths[0]).unwrap(), original);

    // The returning window keeps its own text and can save it to its original file.
    host_window_frame(&mut harness, first, [egui::Event::WindowFocused(true)]);
    with_host(harness.state().id, |host| {
        let window = &host.app.window_states[&host.document_viewports[&first]];
        assert_eq!(window.edit.buffer, "Draft in north");
        assert_eq!(window.edit_document_id, Some(first));
    });
    let modifiers = crate::ui::scenario_tests::command_modifiers(&harness.ctx);
    host_window_frame(
        &mut harness,
        first,
        [
            egui::Event::ModifiersChanged(modifiers),
            crate::ui::scenario_tests::key_event(Key::S, modifiers),
        ],
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.step();
        if fs::read_to_string(&paths[0])
            .unwrap()
            .contains("Draft in north")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "saving the returning editor writes its draft"
        );
    }
    let south = fs::read_to_string(&paths[1]).unwrap();
    assert!(south.contains("Saved in south"));
    assert!(!south.contains("Draft in north"));
}

/// Shows save progress and its Cancel button only in the window doing the work.
#[test]
fn export_progress_stays_in_its_document_window() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let [owner, other, _] = host_document_ids(&harness, &paths);
    let message = with_host(harness.state().id, |host| {
        let revision = host.app.workspace.documents[&owner].revision;
        let token = host.app.next_job_token(owner, revision);
        host.app.pending_exports.insert(owner, token);
        Message::new("dialog-export-preparing").resolve(host.app.language)
    });

    // Paint each file after its layout settles, then edit and save in the free window.
    for document in [owner, other] {
        host_window_frame(&mut harness, document, []);
        let output = host_window_frame(&mut harness, document, []);
        let visible = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains(&message))
        });
        assert_eq!(
            visible,
            document == owner,
            "save progress in window {document}"
        );
    }
    type_and_save_in_host_window(&mut harness, other, "Independent save", &paths[1]);
    assert!(with_host(harness.state().id, |host| host
        .app
        .pending_exports
        .contains_key(&owner)));
}

/// Keeps the formatting notice and the data-loss report in their own file windows.
#[test]
fn import_notice_stays_with_its_document() {
    let directory = crate::ui::tests::TestDirectory::new();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
    let paths = [
        "interaction-workflow.md",
        "formatting-only.xlsx",
        "workbook.xlsx",
    ]
    .map(|name| {
        let path = directory.0.join(name);
        fs::copy(samples.join(name), &path).expect("copy the window's input file");
        path
    });
    let inputs = paths.clone();
    let settings = directory.0.join("settings.json");
    let mut harness = Harness::builder()
        .with_size([1000.0, 700.0])
        .build_eframe(move |creation| {
            creation.egui_ctx.set_embed_viewports(false);
            let mut app = TexcelApp::new_with_settings_path(creation, Some(settings));
            app.language = crate::i18n::Language::English;
            app.queue_open_paths(inputs);
            TexcelAppHost::new(app, creation.egui_ctx.viewport_id())
        });

    // Wait for the loader to give each file its own native viewport.
    let deadline = Instant::now() + Duration::from_secs(5);
    let [markdown, formatting, lossy] = loop {
        harness.step();
        let ids = with_host(harness.state().id, |host| {
            paths.each_ref().map(|path| {
                host.app.user_file_paths.iter().find_map(|(id, user_path)| {
                    (user_path == path && host.document_viewports.contains_key(id)).then_some(*id)
                })
            })
        });
        if let [Some(markdown), Some(formatting), Some(lossy)] = ids {
            break [markdown, formatting, lossy];
        }
        assert!(Instant::now() < deadline, "all three file windows open");
    };

    // Read the text painted in each window, including after switching back.
    for (document, expected) in [
        (formatting, true),
        (markdown, false),
        (lossy, false),
        (formatting, true),
    ] {
        let notice = with_host(harness.state().id, |host| {
            Message::new("status-import-formatting-only").resolve(host.app.language)
        });
        // The first child frame measures the footer. The next frame paints it.
        host_window_frame(&mut harness, document, []);
        let output = host_window_frame(&mut harness, document, []);
        let has_notice = output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains(&notice))
        });
        let report_owner = with_host(harness.state().id, |host| {
            host.app.window_states[&host.document_viewports[&document]]
                .active_import_report
                .as_ref()
                .map(|(owner, _)| *owner)
        });
        assert_eq!(
            report_owner,
            (document == lossy).then_some(lossy),
            "report in window {document}"
        );
        assert_eq!(
            has_notice,
            expected,
            "notice in window {document}; window details: {:?}",
            with_host(harness.state().id, |host| host
                .app
                .window_states
                .values()
                .map(|window| (
                    window.document_id,
                    window
                        .import_notice
                        .as_ref()
                        .map(|(owner, notice)| (*owner, notice.resolve(host.app.language)))
                ))
                .collect::<Vec<_>>())
        );
    }
}

/// Sends a file path through the same drop event that the native window receives.
#[derive(Debug)]
struct DroppedCsv(PathBuf);

impl egui::DroppedFile for DroppedCsv {
    /// Returns the path the user dropped into the document window.
    fn path(&self) -> &Path {
        &self.0
    }

    /// Reads the same file if the desktop backend asks for its bytes.
    fn bytes(&self) -> Result<Vec<u8>, String> {
        fs::read(&self.0).map_err(|error| error.to_string())
    }
}

#[test]
/// Keeps a CSV encoding choice in the window that received the file drop.
fn csv_encoding_prompt_allows_editing_and_saving_in_another_window() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let [origin, other, _] = host_document_ids(&harness, &paths);
    let csv = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/cp932-inventory.csv");

    // Drop an actual CP932 CSV into the first window, then wait for the encoding choice.
    harness
        .input_mut()
        .dropped_files
        .push(std::sync::Arc::new(DroppedCsv(csv)));
    host_window_frame(&mut harness, origin, []);
    harness.input_mut().dropped_files.clear();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.step();
        if with_host(harness.state().id, |host| {
            host.app
                .pending_csv_opens
                .values()
                .any(|pending| pending.prompt.is_some())
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the real file needs encoding confirmation"
        );
    }

    let dialog_title = context_text(&harness.ctx, "dialog-csv-settings-title");
    loop {
        let output = host_window_frame(&mut harness, origin, []);
        if output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains(&dialog_title))
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the CSV choice is painted in the window that received the drop"
        );
    }
    let other_output = host_window_frame(&mut harness, other, []);
    assert!(
        !other_output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains(&dialog_title))
        }),
        "the CSV choice is not painted over another document window"
    );

    // The second window must still accept input and write its own file.
    with_host(harness.state().id, |host| {
        for (id, blocked) in [(origin, true), (other, false)] {
            let viewport = host.document_viewports[&id];
            host.app.with_window_state(viewport, Some(id), |app| {
                assert_eq!(
                    app.modal_input_blocked(),
                    blocked,
                    "input gate in window {id}"
                );
            });
        }
    });
    type_and_save_in_host_window(
        &mut harness,
        other,
        "edited with CSV prompt open",
        &paths[1],
    );
    assert!(with_host(harness.state().id, |host| {
        host.app
            .pending_csv_opens
            .values()
            .any(|pending| pending.prompt.is_some())
    }));
}

#[test]
/// Keeps a child window's IME preedit when the root window draws between its frames. Raw
/// input prepared right after the root's pass read the root's focus, so the child's preedit
/// was cancelled and redrawn each time.
fn root_pass_between_child_frames_keeps_the_preedit() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let root_document = with_host(harness.state().id, |host| host.root_document);
    let child = host_document_ids(&harness, &paths)
        .into_iter()
        .find(|id| Some(*id) != root_document)
        .expect("a document has a window of its own");
    click_host_cell(&mut harness, child);
    let mut preedit = String::new();
    for _ in 0..3 {
        preedit.push('あ');
        let shows_preedit = |output: &egui::FullOutput| {
            output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::epaint::Shape::Text(text)
                    if text.galley.job.text.contains(&preedit))
            })
        };
        let output = host_window_frame(
            &mut harness,
            child,
            [egui::Event::Ime(egui::ImeEvent::Preedit {
                text: preedit.clone(),
                active_range_chars: None,
            })],
        );
        assert!(shows_preedit(&output));
        // The root window draws, then the child draws again without new input.
        harness.step();
        let output = host_window_frame(&mut harness, child, []);
        assert!(
            shows_preedit(&output),
            "the preedit {preedit:?} stays after the root drew"
        );
    }
}

#[test]
/// Opens README.md and then the CP932 sample, answering its encoding prompt. README.md
/// replaces the start-up document in the root window, the prompt appears there, and the CSV
/// gets a window of its own that the root registers. The root used to hide once README.md
/// moved to a window of its own, and a hidden root never created the CSV's window.
fn readme_then_cp932_opens_the_csv_in_a_window_of_its_own() {
    let directory = crate::ui::tests::TestDirectory::new();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
    let readme = fs::canonicalize(samples.join("README.md")).expect("the sample exists");
    let cp932 = fs::canonicalize(samples.join("cp932-inventory.csv")).expect("the sample exists");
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
    let readme_id = open_in_host(&mut harness, &readme);
    let root = with_host(harness.state().id, |host| {
        assert_eq!(
            host.root_document,
            Some(readme_id),
            "README.md is in the root window"
        );
        host.root_viewport
    });

    // The encoding prompt appears in the visible root window.
    with_host(harness.state().id, |host| {
        host.app.queue_open_paths([cp932.clone()])
    });
    let title = crate::i18n::context_text(&harness.ctx, "dialog-csv-settings-title");
    let deadline = Instant::now() + Duration::from_secs(5);
    let csv_id = loop {
        harness.step();
        let prompt_shown = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::epaint::Shape::Text(text)
                if text.galley.job.text == title)
        });
        let pending = with_host(harness.state().id, |host| {
            host.app.pending_csv_opens.keys().next().copied()
        });
        if prompt_shown && let Some(id) = pending {
            assert_eq!(
                with_host(harness.state().id, |host| host.app.load_request_viewports
                    [&id]),
                root
            );
            break id;
        }
        assert!(
            Instant::now() < deadline,
            "the CSV prompt appears in the root window"
        );
        std::thread::sleep(Duration::from_millis(5));
    };

    // Choosing Shift_JIS loads the CSV into a new window the root draws.
    with_host(harness.state().id, |host| {
        host.app.with_window_state(root, Some(readme_id), |app| {
            let pending = app
                .pending_csv_opens
                .get_mut(&csv_id)
                .expect("the load waits");
            pending.encoding = crate::csv_adapter::EncodingChoice::ShiftJis;
            pending.delimiter = Some(',');
            app.submit_csv_load(csv_id).expect("the load is submitted");
        });
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        harness.step();
        let (csv_window, readme_open) = with_host(harness.state().id, |host| {
            (
                host.child_viewports()
                    .into_iter()
                    .find(|child| child.document_id == csv_id)
                    .map(|child| child.viewport),
                host.app.workspace.documents.contains_key(&readme_id),
            )
        });
        if let Some(viewport) = csv_window {
            assert_ne!(viewport, root);
            assert!(readme_open, "README.md stays open");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the CSV gets a window of its own"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
/// Moves another open document into the root window when the root's own document closes,
/// so the root keeps drawing the other windows instead of hiding.
fn root_takes_over_another_document_when_its_own_closes() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let ids = host_document_ids(&harness, &paths);
    let (root, first) = with_host(harness.state().id, |host| {
        (
            host.root_viewport,
            host.root_document.expect("the root shows a document"),
        )
    });
    with_host(harness.state().id, |host| {
        host.app
            .with_window_state(root, Some(first), |app| app.request_close_document(first));
    });
    harness.run_steps(3);
    with_host(harness.state().id, |host| {
        let adopted = host.root_document.expect("the root took over a document");
        assert_ne!(adopted, first);
        assert!(ids.contains(&adopted));
        assert_eq!(host.document_viewports[&adopted], root);
        assert_eq!(
            host.child_viewports().len(),
            1,
            "one other document keeps its window"
        );
    });
}

#[test]
/// Opens a second document in a window the size of the first, one step down and to the right.
fn second_window_follows_the_first_one_step_down_and_right() {
    let directory = crate::ui::tests::TestDirectory::new();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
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
    let first = fs::canonicalize(samples.join("tables.md")).expect("the sample exists");
    let second = fs::canonicalize(samples.join("README.md")).expect("the sample exists");
    open_in_host(&mut harness, &first);
    // The first window sits at (200, 150) with a 900x640 content area and has focus.
    let root_outer = egui::Rect::from_min_size(egui::pos2(200.0, 150.0), egui::vec2(900.0, 668.0));
    let root_inner = egui::Rect::from_min_size(egui::pos2(200.0, 178.0), egui::vec2(900.0, 640.0));
    {
        let info = harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        info.outer_rect = Some(root_outer);
        info.inner_rect = Some(root_inner);
        info.focused = Some(true);
        info.monitor_size = Some(egui::vec2(1920.0, 1080.0));
    }
    harness.step();
    let second_id = open_in_host(&mut harness, &second);
    let placement = with_host(harness.state().id, |host| {
        let viewport = host.document_viewports[&second_id];
        host.placements.get(&viewport).copied()
    })
    .expect("the second window has a place");
    assert_eq!(placement.position, root_outer.min + Vec2::splat(24.0));
    assert_eq!(placement.size, root_inner.size());
}

#[test]
/// Creates a newly opened document's window only after its first column fit, so it never
/// shows the default widths first.
fn new_window_waits_for_its_first_column_fit() {
    let directory = crate::ui::tests::TestDirectory::new();
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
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
    open_in_host(
        &mut harness,
        &fs::canonicalize(samples.join("tables.md")).unwrap(),
    );
    let readme = fs::canonicalize(samples.join("README.md")).unwrap();
    with_host(harness.state().id, |host| {
        host.app.queue_open_paths([readme.clone()])
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut saw_waiting_window = false;
    loop {
        harness.step();
        let (document, waiting, listed) = with_host(harness.state().id, |host| {
            let document = host
                .app
                .file_backings
                .iter()
                .find_map(|(id, backing)| (backing.path == readme).then_some(*id));
            let waiting = document.is_some_and(|id| host.app.opening_fits.contains_key(&id));
            let listed = document.is_some_and(|id| {
                host.child_viewports()
                    .iter()
                    .any(|child| child.document_id == id)
            });
            (document, waiting, listed)
        });
        assert!(
            !(waiting && listed),
            "a window waiting for its fit is not created"
        );
        saw_waiting_window |= waiting;
        if document.is_some() && listed {
            break;
        }
        assert!(Instant::now() < deadline, "README.md gets its window");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        saw_waiting_window,
        "the new document waited for its first fit"
    );
}

#[test]
/// Shows the opening progress window while a large file takes time to open, with a share
/// that only grows, and removes it once the document's window is ready.
fn opening_a_slow_file_shows_its_progress_until_the_window_opens() {
    let directory = crate::ui::tests::TestDirectory::new();
    let path = directory.0.join("large.md");
    let mut contents = String::from("| value | note |\n| --- | --- |\n");
    for row in 0..20_000 {
        contents.push_str(&format!("| {row} | row {row} |\n"));
    }
    fs::write(&path, contents).expect("write a large table");
    let path = fs::canonicalize(path).expect("canonicalize the input");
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
    with_host(harness.state().id, |host| {
        host.app.queue_open_paths([path.clone()])
    });
    let progress = crate::ui::opening_progress::opening_viewport_id();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut shown = false;
    let mut last_fraction = 0.0_f32;
    loop {
        harness.step();
        let window_listed = harness.output().viewport_output.contains_key(&progress);
        let (entries, ready) = with_host(harness.state().id, |host| {
            let ready = host
                .app
                .file_backings
                .values()
                .any(|backing| backing.path == path)
                && host.app.opening_fits.is_empty()
                && host.root_document.is_some();
            (host.app.opening_entries(), ready)
        });
        // Entries are read after the frame, so one may have just become due; the window
        // counts once a frame both drew it and still had entries.
        if let Some(entry) = entries.first() {
            assert!(entry.fraction >= last_fraction, "the share never goes back");
            last_fraction = entry.fraction;
            shown |= window_listed;
        }
        if ready {
            harness.step();
            break;
        }
        assert!(Instant::now() < deadline, "the large file opens");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(shown, "a slow opening shows the progress window");
    assert!(
        with_host(harness.state().id, |host| host
            .app
            .opening_entries()
            .is_empty()),
        "the progress ends once the window is ready"
    );
}

#[test]
/// Fits every used column of every table when README.md or the user manual opens in the
/// window host. Fits sent while the first calculation ran were dropped when a table's layout
/// changed meanwhile, and a window that had not drawn yet discarded every result, so most
/// tables kept their default widths.
fn opening_in_the_window_host_fits_every_table() {
    for name in ["samples/README.md", "docs/user-manual.ja.md"] {
        let directory = crate::ui::tests::TestDirectory::new();
        let path = directory.0.join("document.md");
        fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name), &path)
            .expect("copy the document");
        let path = fs::canonicalize(path).expect("canonicalize the copy");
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
        let document_id = open_in_host(&mut harness, &path);
        with_host(harness.state().id, |host| {
            let document = &host.app.workspace.documents[&document_id];
            for table in &document.tables {
                let layout = &document
                    .view(table.id)
                    .expect("the table has a view")
                    .layout;
                let unfitted = (0..=table.extent_end().column)
                    .filter(|column| layout.column(*column).and_then(|c| c.width).is_none())
                    .collect::<Vec<_>>();
                assert!(
                    unfitted.is_empty(),
                    "{name} {}: unfitted {unfitted:?}",
                    table.name
                );
            }
        });
    }
}

#[test]
/// Closing a child window hides it and wakes the root, whose pass is the one that drops the
/// window, and sends the child no Close of its own: on Windows that Close only came back as
/// another close request, and the empty window stayed until the root happened to repaint.
fn closing_a_child_window_wakes_the_root_to_drop_it() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    let document_ids = host_document_ids(&harness, &paths);
    let (root, child) = with_host(harness.state().id, |host| {
        let root_document = host.root_document.expect("the root shows a document");
        let child = document_ids
            .into_iter()
            .find(|document_id| *document_id != root_document)
            .expect("another document has a child window");
        (host.root_viewport, child)
    });
    let viewport = with_host(harness.state().id, |host| host.document_viewports[&child]);

    let output = close_host_window_frame(&mut harness, child);
    assert!(
        !with_host(harness.state().id, |host| host
            .app
            .workspace
            .documents
            .contains_key(&child)),
        "the clean document closes in its own window's pass"
    );
    assert!(
        harness.ctx.has_requested_repaint_for(&root),
        "the root is asked to run and drop the window"
    );
    let closes_itself = output
        .viewport_output
        .get(&viewport)
        .is_some_and(|out| out.commands.contains(&egui::ViewportCommand::Close));
    assert!(!closes_itself, "the child sends itself no Close");
    // Until the root drops it, the window has nothing to draw; it hides at once instead of
    // showing eframe's dark clear color.
    let hides_itself = output.viewport_output.get(&viewport).is_some_and(|out| {
        out.commands
            .contains(&egui::ViewportCommand::Visible(false))
    });
    assert!(hides_itself, "the closed window hides in its own pass");

    // The root's passes then hide the window and stop registering it.
    harness.run_steps(3);
    with_host(harness.state().id, |host| {
        assert!(
            !host
                .document_viewports
                .values()
                .any(|known| *known == viewport)
        );
        assert!(
            !host
                .child_viewports()
                .iter()
                .any(|window| window.viewport == viewport)
        );
    });
}
