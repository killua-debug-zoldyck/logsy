//! A timeline tab of a saved investigation, and a saved profile that
//! is not built in.

use std::io::Write;
use std::time::{Duration, Instant};

use eframe::egui::{Key, Modifiers};
use logsy_app::{SearchInput, TextChange, TimelineFilterChange, WorkbenchConfig, parse_time_range};
use logsy_parser::{BuiltinProfile, Severity, SeverityFilter};

use crate::log_window::{Window, key, key_with};
use crate::support::{must, texts};
use crate::timeline_support::{
    built, choice, choose, click, open, says, show_timeline, text_log, timeline_rows, two_logs,
};

/// Draws until the workbench has nothing of the workspace to do.
fn wait_for_workspace(window: &mut Window) {
    let started = Instant::now();
    loop {
        window.settle();
        if !window.main.workbench().workspace_busy() {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "never done");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_restored_timeline_opens_with_its_filters_on_screen() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 20);
    show_timeline(&mut window);
    let workspace = window.folder.0.join("saved.logsy");
    window
        .main
        .workbench_mut()
        .set_timeline_filter(TimelineFilterChange {
            severity: Some(SeverityFilter::of(&[Severity::Error])),
            time: parse_time_range("2026-03-01 09:00:00", "").ok().flatten(),
            text: TextChange::Set(SearchInput {
                text: "text".to_owned(),
                ..SearchInput::default()
            }),
            ..TimelineFilterChange::default()
        });
    built(&mut window);
    says(&mut window, "5 entries of 40 events");
    window
        .main
        .workbench_mut()
        .save_workspace_as(workspace.clone());
    wait_for_workspace(&mut window);

    let folder = std::mem::replace(&mut window.folder, crate::support::Folder::new());
    drop(window);
    let mut window = Window::in_folder(folder);
    window.main.workbench_mut().open_workspace(workspace);
    wait_for_workspace(&mut window);
    window.main.workbench_mut().confirm_workspace(true);
    built(&mut window);
    says(&mut window, "5 entries of 40 events");
    says(&mut window, "A saved text filter is on.");
    // The line over the filters says the time; Change… shows its field.
    says(&mut window, "from 2026-03-01 09:00:00");
    crate::timeline_support::show_filters(&mut window);
    assert!(
        texts(&window.settle())
            .iter()
            .any(|(_, text)| text == "2026-03-01 09:00:00"),
        "the field shows the time"
    );
    says(&mut window, "by the severity filter: 35");
    assert!(!window.text().contains("Suggested:"), "nothing is asked");
    let shown = timeline_rows(&window.settle());
    assert!(shown.iter().all(|row| row.contains("ERROR")), "{shown:?}");
}

#[test]
fn a_saved_profile_is_shown_by_its_name_and_kept() {
    let mut window = Window::new();
    let a = open(&mut window, "a.log", &text_log(5));
    let mut own = choice(BuiltinProfile::GenericText);
    let text = BuiltinProfile::GenericText.text();
    own.profile = Some(text.replace("Generic timestamped text", "My own format"));
    choose(&mut window, a, own.clone());
    show_timeline(&mut window);
    click(&mut window, "How sources are read");
    says(&mut window, "My own format");
    click(&mut window, "Apply");
    built(&mut window);
    let session = window.main.workbench().session();
    let kept = session.source(a).map(|source| source.reading().clone());
    assert_eq!(kept, Some(own));
}

#[test]
fn a_growing_log_that_nothing_reads_keeps_the_dialog_still() {
    let mut window = Window::new();
    open(&mut window, "a.log", b"nothing\n");
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    // No built-in profile reads it: it is read as text only.
    let none = "Text only";
    crate::live::wait_for(&mut window, none);
    for line in 0..20 {
        let log = std::fs::OpenOptions::new()
            .append(true)
            .open(window.folder.0.join("a.log"));
        must(log.and_then(|mut log| writeln!(log, "more {line}")));
        std::thread::sleep(Duration::from_millis(15));
        let output = window.send(Vec::new());
        let text = crate::support::all_text(&output);
        assert!(text.contains(none), "{text}");
        assert!(!text.contains("Looking at the file"), "{text}");
    }
}

#[test]
fn choosing_not_in_the_timeline_leaves_the_source_out() {
    let (mut window, a, _) = two_logs(WorkbenchConfig::default(), 5);
    show_timeline(&mut window);
    click(&mut window, "How sources are read");
    crate::tabs::click_named(&mut window, "Profile of a.log");
    click(&mut window, "Not read");
    window.act(vec![key(Key::Tab)]);
    click(&mut window, "Apply");
    built(&mut window);
    says(
        &mut window,
        "a.log is not in the timeline: no profile is chosen for it.",
    );
    says(&mut window, "5 entries");
    let session = window.main.workbench().session();
    let kept = session
        .source(a)
        .map(|source| source.reading().profile.clone());
    assert_eq!(kept, Some(None));
}
