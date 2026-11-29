use super::*;

/// Returns the viewports that have document windows: the root and every child window.
fn live_viewports(harness: &Harness<'_, TexcelAppHost>) -> BTreeSet<egui::ViewportId> {
    with_host(harness.state().id, |host| {
        host.document_viewports
            .values()
            .copied()
            .chain([host.root_viewport])
            .collect()
    })
}

/// Steps the host until the root has registered every document window, as a person sees
/// them all before switching to one of them.
fn wait_for_registered_windows(harness: &mut Harness<'_, TexcelAppHost>) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !with_host(harness.state().id, |host| {
        host.document_viewports
            .values()
            .all(|viewport| host.app.registered_windows.contains(viewport))
    }) {
        assert!(
            Instant::now() < deadline,
            "every document window is registered"
        );
        harness.step();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.step();
}

#[test]
// Switching the theme in a child window repaints the other document windows. A closed
// window's last pass and the Help window leave no window state behind, so the repaint never
// names them: egui would make a default viewport for such a name, and eframe would show an
// empty window for it until the root's next pass dropped it.
fn switching_the_theme_in_a_child_window_names_only_document_windows() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    wait_for_registered_windows(&mut harness);
    let ids = host_document_ids(&harness, &paths);
    let host_id = harness.state().id;
    let (child, closing, closing_document) = with_host(host_id, |host| {
        let mut children = ids
            .iter()
            .filter(|id| host.root_document != Some(**id))
            .map(|id| (host.document_viewports[id], *id));
        let (child, _) = children.next().expect("a child window");
        let (closing, closing_document) = children.next().expect("another child window");
        (child, closing, closing_document)
    });
    // One child window closes; eframe still runs its last pass, which ends with Close.
    with_host(host_id, |host| {
        host.app
            .with_window_state(closing, Some(closing_document), |app| {
                app.request_close_document(closing_document)
            });
    });
    harness.run_steps(3);
    let ctx = harness.ctx.clone();
    for viewport in [closing, help_window::help_viewport_id()] {
        let mut raw = harness.input().clone();
        raw.viewport_id = viewport;
        eframe::App::raw_input_hook(harness.state_mut(), &ctx, &mut raw);
    }
    // Until the root's pass gives it the closing callback, the closed window may still draw
    // with the callback it had while it showed its document.
    let mut raw = harness.input().clone();
    raw.viewport_id = closing;
    raw.viewports.entry(closing).or_default().parent = Some(egui::ViewportId::ROOT);
    let mut output = ctx.run_ui(raw, |ui| {
        draw_document_viewport(host_id, closing, closing_document, ui);
    });
    output.textures_delta.clear();
    // The root's next pass gives it the closing callback and then stops registering it.
    harness.run_steps(2);
    let live = live_viewports(&harness);
    assert!(!live.contains(&closing), "the closed window is gone");

    // The child window's pass switches the theme, as its Appearance dialog does.
    let child_document = with_host(host_id, |host| host.document_for_viewport(child));
    let mut raw = harness.input().clone();
    raw.viewport_id = child;
    raw.viewports.entry(child).or_default().parent = Some(egui::ViewportId::ROOT);
    let mut output = ctx.run_ui(raw, |ui| {
        with_host(host_id, |host| {
            host.app.with_window_state(child, child_document, |app| {
                app.theme = crate::settings::ThemeChoice::Dark;
                app.apply_appearance(ui.ctx());
                app.invalidate_shared_window_appearance(ui.ctx());
            });
        });
    });
    output.textures_delta.clear();
    let named = output
        .viewport_output
        .keys()
        .copied()
        .collect::<BTreeSet<_>>();
    assert!(
        named.is_subset(&live),
        "the pass names only document windows: {named:?} vs {live:?}"
    );
}

#[test]
// Ctrl+N in a child window makes a document whose window the root registers on its next
// pass. Until then the child's pass does not send that window its focus: egui would make a
// default viewport for the name, and eframe an empty window, rebuilt once the real one came.
fn a_new_document_from_a_child_window_is_focused_once_registered() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
    wait_for_registered_windows(&mut harness);
    let ids = host_document_ids(&harness, &paths);
    let host_id = harness.state().id;
    let (child, child_document) = with_host(host_id, |host| {
        ids.iter()
            .find(|id| host.root_document != Some(**id))
            .map(|id| (host.document_viewports[id], *id))
            .expect("a child window")
    });
    let registered = harness
        .output()
        .viewport_output
        .keys()
        .copied()
        .collect::<BTreeSet<_>>();

    // The child window's pass makes the document as Ctrl+N does, then settles the windows.
    let ctx = harness.ctx.clone();
    let mut raw = harness.input().clone();
    raw.viewport_id = child;
    raw.viewports.entry(child).or_default().parent = Some(egui::ViewportId::ROOT);
    let mut output = ctx.run_ui(raw, |ui| {
        with_host(host_id, |host| {
            host.app
                .with_window_state(child, Some(child_document), |app| {
                    app.create_new_document(String::new())
                        .expect("a new document is made");
                });
            host.settle_root_window(ui.ctx());
            host.deliver_pending_document_focus(ui.ctx());
        });
    });
    output.textures_delta.clear();
    let named = output
        .viewport_output
        .keys()
        .copied()
        .collect::<BTreeSet<_>>();
    assert!(
        named.is_subset(&registered),
        "the pass names only registered windows: {named:?} vs {registered:?}"
    );

    // The root registers the new window and then brings it forward.
    harness.run_steps(4);
    with_host(host_id, |host| {
        let new_document = *host.app.workspace.order.last().expect("documents");
        let viewport = host.document_viewports[&new_document];
        assert!(host.app.registered_windows.contains(&viewport));
        assert_eq!(
            host.app.pending_document_focus, None,
            "the focus was delivered"
        );
    });
}

#[test]
// A file opened from the startup window gets a child window, which waits for its first column
// fit before it is registered. When the root takes the document over first, that window never
// existed, so the root does not register it just to close it: eframe would create a hidden
// window only to destroy it.
fn a_window_taken_over_before_it_existed_is_not_created_to_close() {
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
    let path = fs::canonicalize(samples.join("tables.md")).expect("the sample exists");
    let host_id = harness.state().id;
    with_host(host_id, |host| host.app.queue_open_paths([path.clone()]));
    let mut named = Vec::new();
    let mut child = None;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        harness.step();
        named.push(
            harness
                .output()
                .viewport_output
                .keys()
                .copied()
                .collect::<BTreeSet<_>>(),
        );
        let (document, root_document) = with_host(host_id, |host| {
            let document = host
                .app
                .file_backings
                .iter()
                .find_map(|(id, backing)| (backing.path == path).then_some(*id));
            if let Some(document) = document
                && child.is_none()
                && let Some(viewport) = host.document_viewports.get(&document)
                && *viewport != host.root_viewport
            {
                child = Some(*viewport);
            }
            (document, host.root_document)
        });
        if document.is_some() && document == root_document {
            break;
        }
        assert!(Instant::now() < deadline, "the root takes the file over");
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.run_steps(4);
    let child = child.expect("the file first got a child window");
    assert!(
        !named.iter().any(|names| names.contains(&child))
            && !harness.output().viewport_output.contains_key(&child),
        "the child window that never existed is never registered"
    );
}
