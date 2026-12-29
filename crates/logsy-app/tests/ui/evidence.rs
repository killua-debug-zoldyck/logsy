//! The dialog that exports the bookmarked records as evidence:
//! opened from the list of bookmarks, raw or redacted chosen every
//! time, and where the files went.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, vec2};
use logsy_app::EvidenceStage;
use logsy_app::ui::sizes;
use logsy_model::ByteOffset;

use crate::accessible::{assert_reached, name, reached_by_tab, spoken, tree};
use crate::log_window::{Window, key, key_with};
use crate::support::{rotate, texts};
use crate::tabs::click_on;

const LOG: &[u8] = b"first line\r\nsecond line\r\nthird line\r\n";

/// The name of the dialog, which is also its heading.
const NAME: &str = "Export evidence";

/// A window on `LOG` with lines 1 and 3 bookmarked and the list of
/// bookmarks open.
fn bookmarked() -> Window {
    let mut window = Window::showing(LOG);
    for start in [0, 25] {
        window
            .main
            .workbench_mut()
            .toggle_line(ByteOffset::new(start));
    }
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    window
}

fn with_dialog() -> Window {
    let mut window = bookmarked();
    click_on(&mut window, "Export evidence…", 0);
    window
}

fn is_open(window: &mut Window) -> bool {
    window.text().contains("Raw: exactly as logged")
}

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

/// Types `path` into the field for the folder, which has the keyboard.
fn type_folder(window: &mut Window, path: &Path) {
    window.act(vec![Event::Text(path.display().to_string())]);
}

fn wait_for_export(window: &mut Window) {
    let started = Instant::now();
    loop {
        window.send(Vec::new());
        let status = window.main.workbench().evidence_export();
        if status.is_some_and(|one| one.stage() != &EvidenceStage::Exporting) {
            window.settle();
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "never exported"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_dialog_says_what_goes_out_and_nothing_is_chosen() {
    let mut window = with_dialog();
    assert!(is_open(&mut window));
    says(&mut window, "2 bookmarked records of 1 file");
    says(&mut window, "Choose raw or redacted first.");
    let reached = reached_by_tab(&mut spoken(window));
    assert!(
        !reached.contains(&(Role::Button, "Export".to_owned())),
        "Export works without a choice: {reached:?}"
    );
    let mut window = with_dialog();
    let destination = window.folder.0.join("evidence");
    click_on(&mut window, "New folder for the evidence", 0);
    type_folder(&mut window, &destination);
    click_on(&mut window, "Export", 0);
    window.act(vec![key(Key::Enter)]);
    window.settle();
    assert!(!destination.exists(), "exported without a choice");
    assert!(window.main.workbench().evidence_export().is_none());
}

#[test]
fn a_raw_export_says_where_its_files_are_and_that_they_are_not_redacted() {
    let mut window = with_dialog();
    click_on(&mut window, "Raw: exactly as logged, secrets included", 0);
    let destination = window.folder.0.join("evidence");
    click_on(&mut window, "New folder for the evidence", 0);
    type_folder(&mut window, &destination);
    window.act(vec![key(Key::Enter)]);
    wait_for_export(&mut window);
    assert_eq!(
        fs::read(destination.join("records.raw")).ok(),
        Some(b"first line\nthird line".to_vec())
    );
    let records = destination.join("records.raw");
    says(&mut window, "Exported 2 records, raw: not redacted.");
    says(&mut window, &records.display().to_string());
    says(&mut window, "manifest.jsonl");
    // The next export is chosen again.
    says(&mut window, "Choose raw or redacted first.");
    assert!(is_open(&mut window));
    let focus = tree(&mut spoken(window)).focus();
    assert_eq!(
        focus,
        (
            Role::TextInput,
            "New folder to export the evidence to".to_owned()
        ),
        "the keyboard left the dialog"
    );
}

#[test]
fn escape_and_close_write_nothing() {
    let mut window = with_dialog();
    click_on(&mut window, "Raw: exactly as logged, secrets included", 0);
    let destination = window.folder.0.join("evidence");
    click_on(&mut window, "New folder for the evidence", 0);
    type_folder(&mut window, &destination);
    window.act(vec![key(Key::Escape)]);
    assert!(!is_open(&mut window));
    click_on(&mut window, "Export evidence…", 0);
    says(&mut window, "Choose raw or redacted first.");
    click_on(&mut window, "Close", 0);
    assert!(!is_open(&mut window));
    assert!(!destination.exists());
    assert!(window.main.workbench().evidence_export().is_none());
}

#[test]
fn a_refusal_is_said_in_the_dialog() {
    let mut window = with_dialog();
    let taken = window.folder.0.join("taken");
    assert!(fs::create_dir(&taken).is_ok());
    click_on(&mut window, "Raw: exactly as logged, secrets included", 0);
    click_on(&mut window, "New folder for the evidence", 0);
    type_folder(&mut window, &taken);
    window.act(vec![key(Key::Enter)]);
    wait_for_export(&mut window);
    says(&mut window, "Not exported: ");
    says(&mut window, "already exists");
    assert!(is_open(&mut window));
}

#[test]
fn shortcuts_of_the_window_do_nothing_behind_the_dialog() {
    let mut window = with_dialog();
    window.act(vec![key_with(Key::G, Modifiers::CTRL)]);
    assert!(!window.text().contains("Byte offset"), "Go to opened");
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    window.act(vec![key_with(Key::F2, Modifiers::CTRL)]);
    assert!(is_open(&mut window));
    assert_eq!(window.main.workbench().listed_bookmarks().len(), 2);
}

#[test]
fn the_keyboard_alone_reaches_every_control_and_exports() {
    let mut window = spoken(with_dialog());
    let dialogs = tree(&mut window);
    let names: Vec<String> = dialogs.all(Role::Dialog).into_iter().map(name).collect();
    assert_eq!(names, [NAME]);
    // The field has the keyboard when the dialog opens.
    let destination = window.folder.0.join("by keys");
    type_folder(&mut window, &destination);
    // Shift + Tab past Redacted to Raw and Space to choose it: Export works
    // then.
    window.act(vec![key_with(Key::Tab, Modifiers::SHIFT)]);
    window.act(vec![key_with(Key::Tab, Modifiers::SHIFT)]);
    window.act(vec![key(Key::Space)]);
    assert_reached(
        &reached_by_tab(&mut window),
        &[
            (
                Role::RadioButton,
                "Raw: exactly as logged, secrets included",
            ),
            (
                Role::RadioButton,
                "Redacted: every match of the rules replaced",
            ),
            (Role::TextInput, "New folder to export the evidence to"),
            (Role::Button, "Export"),
            (Role::Button, "Close"),
            // The cross in the header, which closes as Escape does.
            (Role::Button, "Close Export evidence"),
        ],
    );
    // Back at Raw: Tab past Redacted to the field, Enter exports.
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Tab)]);
    window.act(vec![key(Key::Enter)]);
    wait_for_export(&mut window);
    assert!(destination.join("records.raw").exists());
}

#[test]
fn in_a_small_window_every_control_stays_in_view() {
    let mut window = bookmarked();
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.settle();
    click_on(&mut window, "Export evidence…", 0);
    let shown = texts(&window.settle());
    for control in [
        "Raw: exactly as logged, secrets included",
        "Export",
        "Close",
    ] {
        let place = shown.iter().rev().find(|(_, text)| text == control);
        let Some((place, _)) = place else {
            panic!("{control} is not drawn");
        };
        assert!(
            place.max.y <= sizes::MIN_WINDOW[1] && place.max.x <= sizes::MIN_WINDOW[0],
            "{control} at {place:?}"
        );
    }
}

#[test]
fn what_the_dialog_says_follows_a_rotated_file() {
    let mut window = with_dialog();
    says(&mut window, "2 bookmarked records of 1 file");
    rotate(&window.folder.0.join("app.log"), "another file\r\n");
    let started = Instant::now();
    while !window.text().contains("No current bookmarks to export") {
        assert!(started.elapsed() < Duration::from_secs(10), "never stale");
        std::thread::sleep(Duration::from_millis(2));
    }
    says(
        &mut window,
        "2 bookmarks are left out: stale or unverified.",
    );
}

#[test]
fn the_log_behind_the_dialog_never_takes_the_keyboard() {
    let mut window = spoken(with_dialog());
    // A click on a choice leaves no control with the keyboard.
    click_on(&mut window, "Raw: exactly as logged, secrets included", 0);
    let focus = tree(&mut window).focus();
    assert_ne!(focus, (Role::ListBox, "Log app.log".to_owned()));
    let scrolled = window
        .main
        .workbench_mut()
        .view()
        .map(|view| view.rows.top());
    window.act(vec![key(Key::End)]);
    let now = window
        .main
        .workbench_mut()
        .view()
        .map(|view| view.rows.top());
    assert_eq!(now, scrolled, "End scrolled the log behind the dialog");
}

#[test]
fn the_choice_comes_first_and_export_is_in_the_footer() {
    let mut window = spoken(with_dialog());
    let tree = tree(&mut window);
    let bounds = |wanted: &str| {
        let node = tree.all(Role::Button).into_iter();
        let node = node
            .into_iter()
            .find(|node| crate::accessible::name(node) == wanted);
        node.and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no {wanted}"))
    };
    let export = bounds("Export");
    let close = bounds("Close");
    let cross = bounds("Close Export evidence");
    assert!(
        (export.y0 - close.y0).abs() <= 1.0,
        "Export is not beside Close"
    );
    assert!(
        (close.x1 - cross.x1).abs() <= 1.0,
        "the buttons are not at the right"
    );
    let drawn = crate::support::texts(&window.settle());
    let top = |text: &str| {
        let found = drawn.iter().find(|(_, one)| one == text);
        found
            .map(|(rect, _)| rect.min.y)
            .unwrap_or_else(|| panic!("no {text:?}"))
    };
    assert!(
        top("Content") < top("Folder"),
        "the folder comes before the choice"
    );
}
