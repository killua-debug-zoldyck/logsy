use eframe::egui::{Event, Key, Modifiers};

use crate::log_window::{Window, key, key_with};
use crate::support::must;
use crate::tabs::{click_on, place, use_menu};

#[test]
fn workspace_menu_keys_and_confirmation() {
    let mut w = Window::showing(b"one\ntwo\n");
    let path = w.folder.0.join("case.logsy");
    let ctrl = Modifiers::CTRL;
    let shift = ctrl.plus(Modifiers::SHIFT);
    click_on(&mut w, "File", 0);
    for name in [
        "Open workspace…",
        "Save as new workspace…",
        "Save workspace",
    ] {
        assert!(w.text().contains(name), "{name}")
    }
    w.act(vec![key(Key::Escape)]);
    w.act(vec![key_with(Key::ArrowDown, ctrl)]);
    w.act(vec![key_with(Key::F2, ctrl)]);
    w.act(vec![key_with(Key::S, shift)]);
    assert!(w.text().contains("Keeps the open files"));
    w.act(vec![
        Event::Text(path.display().to_string()),
        key(Key::Enter),
    ]);
    wait(&mut w);
    assert!(w.text().contains("Workspace saved"));
    let saved = must(must(logsy_workspace::Workspace::open(&path)).investigation());
    assert!(saved.bookmarks[0].digest.is_some());
    w.act(vec![key_with(Key::S, ctrl)]);
    wait(&mut w);
    use_menu(&mut w, "File", "Save workspace");
    wait(&mut w);
    use_menu(&mut w, "File", "Save as new workspace…");
    click_on(&mut w, "Cancel", 0);
    use_menu(&mut w, "File", "Open workspace…");
    click_on(&mut w, "Cancel", 0);
    w.act(vec![key_with(Key::I, ctrl)]);
    w.act(vec![
        Event::Text(path.display().to_string()),
        key(Key::Enter),
    ]);
    wait(&mut w);
    assert!(
        w.text()
            .contains("Open 1 source? Replace the open tab and clear closed tabs.")
    );
    assert!(w.text().contains("app.log"));
    let old = w.main.workbench().session().active();
    click_on(&mut w, "Cancel", 0);
    assert_eq!(w.main.workbench().session().active(), old);
}

#[test]
fn the_workspace_file_is_asked_for_in_a_dialog_that_moves_nothing() {
    let mut w = Window::showing(b"one\ntwo\n");
    let before = place(&mut w, "two", 0);
    w.act(vec![key_with(
        Key::S,
        Modifiers::CTRL.plus(Modifiers::SHIFT),
    )]);
    let shown = w.text();
    assert!(shown.contains("Save as new workspace"), "{shown}");
    assert_eq!(place(&mut w, "two", 0), before, "the log moved");
    w.act(vec![key(Key::Escape)]);
    assert!(!w.text().contains("Keeps the open files"));
}

fn wait(w: &mut Window) {
    let start = std::time::Instant::now();
    while w.main.workbench().workspace_busy() {
        w.send(vec![]);
        assert!(start.elapsed().as_secs() < 10);
    }
}

#[test]
fn changed_workspace_source_has_a_reason_and_a_safe_title() {
    let mut w = Window::showing(b"one\ntwo\n");
    let path = w.folder.0.join("changed.logsy");
    let mut saved = w
        .main
        .workbench()
        .session()
        .snapshot()
        .into_investigation(&logsy_model::CancellationToken::new())
        .unwrap();
    saved.sources[0].label = "bad\u{202e}title".into();
    must(must(logsy_workspace::Workspace::create(&path)).save_investigation(&saved));
    must(std::fs::write(&saved.sources[0].path, b"x"));
    w.main.workbench_mut().open_workspace(path);
    wait(&mut w);
    click_on(&mut w, "Open sources", 0);
    let text = w.text();
    assert!(
        text.contains("Changed:") && text.contains("truncated"),
        "{text}"
    );
    assert!(!text.contains('\u{202e}'));
}

#[test]
fn network_preview_warns_and_skips_without_contact() {
    let mut w = Window::showing(b"local\n");
    let mut saved = w
        .main
        .workbench()
        .session()
        .snapshot()
        .into_investigation(&logsy_model::CancellationToken::new())
        .unwrap();
    let mut remote = saved.sources[0].clone();
    remote.path = r"\\example.invalid\share\private.log".into();
    saved.sources.push(remote);
    let path = w.folder.0.join("network.logsy");
    must(must(logsy_workspace::Workspace::create(&path)).save_investigation(&saved));
    w.main.workbench_mut().open_workspace(path);
    wait(&mut w);
    let text = w.text();
    assert!(
        text.contains("NETWORK") && text.contains("credentials") && text.contains("private.log"),
        "{text}"
    );
    assert_eq!(w.main.workbench().session().sources().len(), 1);
    click_on(&mut w, "Skip network sources", 0);
    assert!(w.text().contains("original workspace"));
    assert_eq!(w.main.workbench().session().sources().len(), 1);
}

#[test]
fn current_workspace_stays_visible_after_dismissing_the_notice() {
    let mut w = Window::showing(b"first\n");
    let path = w.folder.0.join("visible.logsy");
    w.main.workbench_mut().save_workspace_as(path);
    wait(&mut w);
    click_on(&mut w, "Dismiss", 0);
    assert!(w.text().contains("visible.logsy"));
}

#[test]
fn with_no_tab_open_the_workspace_question_replaces_none() {
    let mut w = Window::showing(b"first\n");
    let path = w.folder.0.join("case.logsy");
    w.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut w);
    w.act(vec![key_with(Key::W, Modifiers::CTRL)]);
    w.act(vec![key_with(Key::I, Modifiers::CTRL)]);
    w.act(vec![
        Event::Text(path.display().to_string()),
        key(Key::Enter),
    ]);
    wait(&mut w);
    let text = w.text();
    assert!(text.contains("Open 1 source? Clear closed tabs."), "{text}");
    assert!(!text.contains("Replace"), "{text}");
}

#[test]
fn empty_save_needs_consent_before_replacing_sources() {
    let mut w = Window::showing(b"first\n");
    let path = w.folder.0.join("keep.logsy");
    w.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut w);
    let before = must(std::fs::read(&path));
    w.act(vec![key_with(Key::W, Modifiers::CTRL)]);
    assert!(w.main.workbench().session().tabs().is_empty());
    w.act(vec![key_with(Key::S, Modifiers::CTRL)]);
    wait(&mut w);
    assert!(
        must(std::fs::read(&path)) == before,
        "saved before confirmation"
    );
    click_on(&mut w, "Cancel", 0);
    assert!(must(std::fs::read(&path)) == before);
    use_menu(&mut w, "File", "Save workspace");
    wait(&mut w);
    click_on(&mut w, "Save empty workspace", 0);
    wait(&mut w);
    let saved = must(must(logsy_workspace::Workspace::open(&path)).investigation());
    assert!(saved.sources.is_empty());
}

#[test]
fn long_workspace_names_leave_room_for_the_tabs_and_save_controls() {
    let mut w = Window::showing(b"one\n");
    let path = w.folder.0.join(format!("{}.logsy", "a".repeat(100)));
    w.main.workbench_mut().save_workspace_as(path);
    wait(&mut w);
    let text = w.text();
    assert!(text.contains("app.log"), "long name hid the tab: {text}");
    assert!(
        text.contains("Reader settings"),
        "long name hid the log's controls"
    );
    w.act(vec![key_with(Key::W, Modifiers::CTRL)]);
    w.act(vec![key_with(Key::S, Modifiers::CTRL)]);
    wait(&mut w);
    assert!(w.text().contains("Save empty workspace"));
}

#[test]
fn bookmark_note_survives_a_new_window() {
    let mut w = Window::showing(b"one\ntwo\n");
    let path = w.folder.0.join("notes.logsy");
    for k in [Key::ArrowDown, Key::F2, Key::B] {
        w.act(vec![key_with(k, Modifiers::CTRL)]);
    }
    w.act(vec![key(Key::Home)]);
    click_on(&mut w, "Edit note", 0);
    let note = "  first\nsecond\u{202e}  ";
    w.act(vec![Event::Paste(note.into())]);
    assert!(!w.text().contains('\u{202e}'));
    click_on(&mut w, "Apply note", 0);
    assert!(w.text().contains("first"));
    w.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut w);
    let mut other = Window::new();
    other.main.workbench_mut().open_workspace(path);
    wait(&mut other);
    click_on(&mut other, "Open sources", 0);
    other.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    assert!(other.text().contains("second"));
    let listed = other.main.workbench().listed_bookmarks();
    assert_eq!(listed[0].bookmark.line, 2);
    assert_eq!(listed[0].annotation, Some(note));
    assert!(!listed[0].stale && !listed[0].unverified);
}

#[test]
fn closing_warns_and_ctrl_s_includes_the_draft() {
    use eframe::egui::{ViewportCommand, ViewportEvent};
    let mut w = Window::showing(b"one\ntwo\n");
    let path = w.folder.0.join("draft.logsy");
    for k in [Key::ArrowDown, Key::F2, Key::B] {
        w.act(vec![key_with(k, Modifiers::CTRL)]);
    }
    w.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut w);
    w.act(vec![key(Key::Home)]);
    click_on(&mut w, "Edit note", 0);
    w.act(vec![Event::Text("draft text".into())]);
    let close = |w: &mut Window| {
        let mut input = crate::support::input(vec![]);
        input
            .viewports
            .entry(input.viewport_id)
            .or_default()
            .events
            .push(ViewportEvent::Close);
        let out = crate::support::frame(&w.ctx, input, |ui| w.main.draw(ui));
        out.viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .any(|c| matches!(c, ViewportCommand::CancelClose))
    };
    assert!(close(&mut w));
    click_on(&mut w, "Keep editing", 0);
    w.act(vec![key_with(Key::S, Modifiers::CTRL)]);
    wait(&mut w);
    let saved = must(must(logsy_workspace::Workspace::open(&path)).investigation());
    assert_eq!(saved.bookmarks[0].annotation.as_deref(), Some("draft text"));
    assert!(!close(&mut w));
    click_on(&mut w, "Edit note", 0);
    w.act(vec![Event::Paste("x".repeat(16385))]);
    w.act(vec![key_with(Key::S, Modifiers::CTRL)]);
    wait(&mut w);
    assert!(w.text().contains("16384"));
    assert!(close(&mut w));
    click_on(&mut w, "Discard and close", 0);
    assert!(!close(&mut w));
}

/// A window with a named workspace and a bookmark note that is not saved.
fn with_unsaved_note() -> (Window, std::path::PathBuf) {
    let mut w = Window::showing(b"one\ntwo\n");
    let path = w.folder.0.join("named.logsy");
    for k in [Key::ArrowDown, Key::F2, Key::B] {
        w.act(vec![key_with(k, Modifiers::CTRL)]);
    }
    w.main.workbench_mut().save_workspace_as(path.clone());
    wait(&mut w);
    w.act(vec![key(Key::Home)]);
    click_on(&mut w, "Edit note", 0);
    w.act(vec![Event::Text("kept".into())]);
    (w, path)
}

#[test]
fn closing_with_a_named_workspace_can_save_it_and_close() {
    use eframe::egui::ViewportCommand;
    let (mut w, path) = with_unsaved_note();
    let asked = crate::menus::asked_to_close(&mut w);
    assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
    for choice in [
        "Save workspace and close",
        "Keep editing",
        "Discard and close",
    ] {
        assert!(w.text().contains(choice), "{choice}");
    }
    // The close is asked in some frame of the save; each frame is looked at.
    let at = crate::tabs::place(&mut w, "Save workspace and close", 0).center();
    let mut asked = Vec::new();
    for event in [
        Event::PointerMoved(at),
        crate::log_window::press(at, true),
        crate::log_window::press(at, false),
    ] {
        asked.extend(crate::menus::commands_while(&mut w, vec![event]));
    }
    let started = std::time::Instant::now();
    while !asked.contains(&ViewportCommand::Close) {
        asked.extend(crate::menus::commands_while(&mut w, Vec::new()));
        assert!(started.elapsed().as_secs() < 10, "never closes: {asked:?}");
    }
    let saved = must(must(logsy_workspace::Workspace::open(&path)).investigation());
    assert_eq!(saved.bookmarks[0].annotation.as_deref(), Some("kept"));
    // Nothing is left to stop the close.
    let asked = crate::menus::asked_to_close(&mut w);
    assert!(!asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
}

#[test]
fn a_save_and_close_that_fails_keeps_logsy_open_with_the_note() {
    use eframe::egui::ViewportCommand;
    let (mut w, path) = with_unsaved_note();
    must(std::fs::remove_file(&path));
    must(std::fs::create_dir(&path));
    crate::menus::asked_to_close(&mut w);
    click_on(&mut w, "Save workspace and close", 0);
    wait(&mut w);
    let asked = crate::menus::commands_while(&mut w, Vec::new());
    assert!(!asked.contains(&ViewportCommand::Close), "{asked:?}");
    assert!(w.main.workbench().session().tabs().len() == 1);
    let listed = w.main.workbench().listed_bookmarks();
    assert_eq!(listed[0].annotation, Some("kept"));
    // Closing still asks.
    let asked = crate::menus::asked_to_close(&mut w);
    assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
}

#[test]
fn without_a_named_workspace_closing_offers_no_save() {
    let mut w = Window::showing(b"one\ntwo\n");
    for k in [Key::ArrowDown, Key::F2, Key::B] {
        w.act(vec![key_with(k, Modifiers::CTRL)]);
    }
    w.act(vec![key(Key::Home)]);
    click_on(&mut w, "Edit note", 0);
    w.act(vec![Event::Text("draft".into())]);
    crate::menus::asked_to_close(&mut w);
    let text = w.text();
    assert!(text.contains("Discard and close"), "{text}");
    assert!(!text.contains("Save workspace and close"), "{text}");
}
