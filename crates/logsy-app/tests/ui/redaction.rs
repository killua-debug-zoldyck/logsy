//! Redaction in the evidence dialog: rules edited in it, the
//! preview of what they replace, and the redacted export.

use std::fs;
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, vec2};
use logsy_app::ui::sizes;
use logsy_app::{EvidenceStage, RedactionStage};
use logsy_model::ByteOffset;

use crate::accessible::{reached_by_tab, spoken};
use crate::log_window::{Window, key, key_with};
use crate::support::texts;
use crate::tabs::click_on;

const LOG: &[u8] = b"user=alice password=hunter2\r\nnothing\r\nagain hunter2 here\r\n";

const REDACTED: &str = "Redacted: every match of the rules replaced";
const WITHHOLD: &str = "withholds it";

/// A window on `LOG` with lines 1 and 3 bookmarked, the dialog open and
/// Redacted chosen. The pattern of the first rule has the keyboard.
fn redacting() -> Window {
    let mut window = Window::showing(LOG);
    for start in [0, 38] {
        window
            .main
            .workbench_mut()
            .toggle_line(ByteOffset::new(start));
    }
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    click_on(&mut window, "Export evidence…", 0);
    click_on(&mut window, REDACTED, 0);
    click_on(&mut window, "Text to find", 0);
    window
}

fn says(window: &mut Window, expected: &str) {
    let text = window.text();
    assert!(text.contains(expected), "{expected:?} is not in {text}");
}

fn wait(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let started = Instant::now();
    loop {
        window.send(Vec::new());
        if done(window) {
            window.settle();
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn wait_for_preview(window: &mut Window) {
    wait(window, "the preview", |window| {
        let preview = window.main.workbench().redaction_preview();
        preview.is_some_and(|one| one.stage() != &RedactionStage::Previewing)
    });
}

fn wait_for_export(window: &mut Window) {
    wait(window, "the export", |window| {
        let status = window.main.workbench().evidence_export();
        status.is_some_and(|one| one.stage() != &EvidenceStage::Exporting)
    });
}

/// Types `hunter2` into the pattern, withholds it and previews.
fn previewed() -> Window {
    let mut window = redacting();
    window.act(vec![Event::Text("hunter2".to_owned())]);
    click_on(&mut window, WITHHOLD, 0);
    click_on(&mut window, "Preview", 0);
    wait_for_preview(&mut window);
    window
}

fn is_reached(window: Window, role: Role, name: &str) -> bool {
    let reached = reached_by_tab(&mut spoken(window));
    reached.contains(&(role, name.to_owned()))
}

#[test]
fn the_preview_lists_each_span_and_the_redacted_export_holds_no_secret() {
    let mut window = previewed();
    says(
        &mut window,
        "2 spans will be replaced. Nothing is written until you export.",
    );
    says(
        &mut window,
        "app.log, record 1, line 1: «hunter2» → «[REDACTED]», rule 1",
    );
    says(
        &mut window,
        "app.log, record 2, line 3: «hunter2» → «[REDACTED]», rule 1",
    );

    let destination = window.folder.0.join("evidence");
    click_on(&mut window, "New folder for the evidence", 0);
    window.act(vec![Event::Text(destination.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    wait_for_export(&mut window);
    let records = destination.join("records.redacted");
    assert_eq!(
        fs::read_to_string(&records).ok().as_deref(),
        Some("user=alice password=[REDACTED]\nagain [REDACTED] here")
    );
    for file in fs::read_dir(&destination).into_iter().flatten().flatten() {
        let bytes = fs::read(file.path()).unwrap_or_default();
        assert!(
            !bytes.windows(7).any(|window| window == b"hunter2"),
            "{file:?}"
        );
    }
    says(&mut window, "Exported 2 records, redacted.");
    says(&mut window, &records.display().to_string());
    says(&mut window, "Choose raw or redacted first.");
}

#[test]
fn export_works_only_with_a_current_preview() {
    let mut window = redacting();
    window.act(vec![Event::Text("hunter2".to_owned())]);
    click_on(&mut window, WITHHOLD, 0);
    says(&mut window, "Preview the redaction before exporting it.");
    let mut window = previewed();
    assert!(!window.text().contains("Preview the redaction before"));
    // Another pattern: the list is of the old one.
    click_on(&mut window, "hunter2", 0);
    window.act(vec![Event::Text("x".to_owned())]);
    says(
        &mut window,
        "The rules or the bookmarks changed since the preview: preview again.",
    );
    says(&mut window, "Preview the redaction before exporting it.");
    assert!(!window.text().contains("«hunter2»"), "an old list is shown");
    assert!(!is_reached(window, Role::Button, "Export"));
}

#[test]
fn a_wrong_pattern_and_an_undecided_rule_say_why() {
    let mut window = redacting();
    window.act(vec![Event::Text("hunter2".to_owned())]);
    // Enter in the pattern previews.
    window.act(vec![key(Key::Enter)]);
    wait_for_preview(&mut window);
    says(
        &mut window,
        "Not previewed: Rule 1: choose whether the manifest shows its pattern.",
    );

    let mut window = redacting();
    window.act(vec![Event::Text("(hunter".to_owned())]);
    click_on(&mut window, "Regex", 0);
    click_on(&mut window, WITHHOLD, 0);
    click_on(&mut window, "Preview", 0);
    wait_for_preview(&mut window);
    says(&mut window, "Not previewed: redaction rule 1: ");
}

#[test]
fn rules_are_added_and_removed() {
    let mut window = redacting();
    window.act(vec![Event::Text("hunter2".to_owned())]);
    click_on(&mut window, "Add rule", 0);
    // The new rule's pattern has the keyboard.
    window.act(vec![Event::Text("alice".to_owned())]);
    let draft_texts = |window: &mut Window| {
        let shown = texts(&window.settle());
        let rules = shown
            .iter()
            .filter(|(_, text)| text == "Replace with")
            .count();
        // Exactly: the log has "alice" in a longer line.
        (rules, shown.iter().any(|(_, text)| text == "alice"))
    };
    assert_eq!(draft_texts(&mut window), (2, true));
    // The second rule's, by its name: the list of bookmarks below has a
    // Remove too, and the rule's may be scrolled out of sight.
    crate::tabs::click_named(&mut window, "Remove rule 2");
    assert_eq!(draft_texts(&mut window), (1, false));
}

#[test]
fn every_control_of_a_rule_is_reached_and_named() {
    let window = redacting();
    let reached = reached_by_tab(&mut spoken(window));
    for (role, name) in [
        (Role::TextInput, "Name of rule 1"),
        (Role::TextInput, "Pattern of rule 1"),
        (Role::CheckBox, "Regular expression, rule 1"),
        (Role::CheckBox, "Match case, rule 1"),
        (Role::CheckBox, "Whole word, rule 1"),
        (Role::TextInput, "Replacement of rule 1"),
        (
            Role::RadioButton,
            "The manifest shows the pattern of rule 1",
        ),
        (
            Role::RadioButton,
            "The manifest withholds the pattern of rule 1",
        ),
        (Role::Button, "Remove rule 1"),
        (Role::Button, "Add rule"),
        (Role::Button, "Preview"),
        (Role::Button, "Close"),
    ] {
        assert!(
            reached.contains(&(role, name.to_owned())),
            "{name} is not in {reached:?}"
        );
    }
}

#[test]
fn in_a_small_window_the_folder_and_close_stay_in_view() {
    let mut window = Window::showing(LOG);
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.main.workbench_mut().toggle_line(ByteOffset::new(0));
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    click_on(&mut window, "Export evidence…", 0);
    click_on(&mut window, REDACTED, 0);
    let shown = texts(&window.settle());
    for control in ["Export", "Close"] {
        let place = shown.iter().rev().find(|(_, text)| text == control);
        let Some((place, _)) = place else {
            panic!("{control} is not drawn");
        };
        assert!(
            place.max.y <= sizes::MIN_WINDOW[1] && place.max.x <= sizes::MIN_WINDOW[0],
            "{control} at {place:?}"
        );
    }
    // The rules scroll into view as the keyboard reaches them; each shows
    // that it has it. A click on a choice leaves the keyboard nowhere.
    window.act(vec![key(Key::Tab)]);
    let reached = reached_by_tab(&mut spoken(window));
    for name in ["Add rule", "Preview", "Remove rule 1"] {
        assert!(
            reached.contains(&(Role::Button, name.to_owned())),
            "{name} is not in {reached:?}"
        );
    }
}

#[test]
fn rules_that_find_nothing_say_so() {
    let mut window = redacting();
    window.act(vec![Event::Text("not in the log".to_owned())]);
    click_on(&mut window, WITHHOLD, 0);
    click_on(&mut window, "Preview", 0);
    wait_for_preview(&mut window);
    says(
        &mut window,
        "The rules find nothing: these records would be exported as they are. Check the rules.",
    );
}

#[test]
fn in_a_small_window_what_the_preview_found_comes_into_view() {
    let mut window = Window::showing(LOG);
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.main.workbench_mut().toggle_line(ByteOffset::new(0));
    window.act(vec![key_with(Key::B, Modifiers::CTRL)]);
    click_on(&mut window, "Export evidence…", 0);
    click_on(&mut window, REDACTED, 0);
    // In the smallest window the rule's field is at the edge of what the
    // dialog scrolls: the keyboard brings it into view, as a user would.
    window.ctx.enable_accesskit();
    for _ in 0..12 {
        if crate::accessible::tree(&mut window).focus().1 == "Pattern of rule 1" {
            break;
        }
        window.act(vec![key(Key::Tab)]);
    }
    assert_eq!(
        crate::accessible::tree(&mut window).focus().1,
        "Pattern of rule 1"
    );
    window.act(vec![Event::Text("hunter2".to_owned())]);
    // The rest of the rule by keys: past Regex, Match case, Whole word,
    // the replacement and "shows", to "withholds".
    for _ in 0..6 {
        window.act(vec![key(Key::Tab)]);
    }
    window.act(vec![key(Key::Space)]);
    window.act(vec![key(Key::Enter)]);
    assert!(
        window.main.workbench().redaction_preview().is_none(),
        "Enter on a choice"
    );
    // Back to the pattern, where Enter previews.
    for _ in 0..6 {
        window.act(vec![key_with(Key::Tab, Modifiers::SHIFT)]);
    }
    window.act(vec![key(Key::Enter)]);
    wait_for_preview(&mut window);
    let shown = texts(&window.settle());
    let said = "1 span will be replaced. Nothing is written until you export.";
    let place = shown.iter().find(|(_, text)| text == said);
    let Some((place, _)) = place else {
        panic!("{said} is not drawn");
    };
    assert!(place.max.y <= sizes::MIN_WINDOW[1], "{said} at {place:?}");
}
