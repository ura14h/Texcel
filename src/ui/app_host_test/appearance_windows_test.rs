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

#[test]
// Switching the theme in a child window repaints the other document windows. A closed
// window's last pass and the Help window leave no window state behind, so the repaint never
// names them: egui would make a default viewport for such a name, and eframe would show an
// empty window for it until the root's next pass dropped it.
fn switching_the_theme_in_a_child_window_names_only_document_windows() {
    let directory = crate::ui::tests::TestDirectory::new();
    let (mut harness, paths) = host_with_three_documents(&directory.0);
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
