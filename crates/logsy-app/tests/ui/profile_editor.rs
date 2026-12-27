//! Profiles of one's own in the setup drawer: load a profile file, start
//! from a copy, edit it with a live sample, save it, and make one for a file
//! no built-in reads (UI redesign phase 6).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers, Pos2, Rect, vec2};
use logsy_app::ui::sizes;
use logsy_app::{PreviewReport, PreviewStage};
use logsy_parser::{BuiltinProfile, ProfileLimits, copy_profile_text};

use crate::accessible::Tree;
use crate::log_window::{Window, key, key_with};
use crate::setup_support::{
    card, click_card, drawer_heading, open_drawer, open_drawer_by_keys, profile_of, web_log,
};
use crate::support::must;
use crate::timeline_room::{focus_is_seen, focused};
use crate::timeline_support::{click, open, says};

const UTC: &str = "Generic timestamped text, UTC";
const COPY: &str = "Copy of Generic timestamped text, UTC";
const FIELD_PATTERN: &str = "Pattern of field 1, with a group of its name";

/// A window with `web.log` in the owner's format and its drawer open.
fn drawer(count: u32) -> (Window, logsy_model::SourceId) {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    window.size = vec2(1200.0, 1800.0);
    let source = open(&mut window, "web.log", &web_log(count, "Z"));
    open_drawer(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    (window, source)
}

/// Gives the keyboard to the control whose name is `name`, or starts with
/// it and a full stop, as a field with a mistake says it.
fn focus(window: &mut Window, name: &str) {
    let mut passed = Vec::new();
    for _ in 0..200 {
        window.send(vec![key(Key::Tab)]);
        let now = focused(&window.settle());
        if now == name || now.starts_with(&format!("{name}. ")) {
            return;
        }
        passed.push(now);
    }
    panic!("{name:?} is not reached: {passed:?}");
}

/// Presses the button named `name`.
fn press(window: &mut Window, name: &str) {
    focus(window, name);
    window.act(vec![key(Key::Space)]);
}

/// Types `text` in place of what the field named `name` holds.
fn type_in(window: &mut Window, name: &str, text: &str) {
    focus(window, name);
    window.send(vec![key_with(Key::A, Modifiers::COMMAND)]);
    window.act(vec![Event::Text(text.to_owned())]);
}

/// Opens the editor on a copy of the card `name`.
fn copy(window: &mut Window, name: &str) {
    press(window, &format!("Copy {name} as a new profile of your own"));
    crate::live::wait_for(window, "New profile, from a copy of");
}

/// The preview, once it is read.
fn sampled(window: &mut Window) -> PreviewReport {
    let started = Instant::now();
    loop {
        window.settle();
        let preview = window.main.workbench().preview_state();
        if let Some(PreviewStage::Ready(report)) = preview.map(|preview| &preview.stage) {
            return (**report).clone();
        }
        assert!(started.elapsed().as_secs() < 10, "no sample: {preview:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Copies the UTC card and adds `time_taken` with `pattern`, an integer in
/// milliseconds.
fn owners_profile(window: &mut Window, pattern: &str) {
    copy(window, UTC);
    press(window, "Add a field");
    type_in(window, "Name of field 1", "time_taken");
    type_in(window, FIELD_PATTERN, pattern);
    click(window, "integer");
    press(window, "Unit of field 1");
    click(window, "ms");
}

/// A path in the window's folder.
fn path_in(window: &Window, name: &str) -> PathBuf {
    window.folder.0.join(name)
}

#[test]
fn a_copy_with_a_time_taken_field_reads_its_values_and_save_and_apply_reads_the_file_with_it() {
    let (mut window, source) = drawer(150);
    owners_profile(&mut window, r"time-taken-ms=(?<time_taken>\d+)");
    let report = sampled(&mut window);
    assert_eq!(report.preview.name, COPY);
    let field = &report.preview.totals.fields[0];
    assert_eq!((field.name.as_str(), field.values), ("time_taken", 100));
    // The table of fields and the sample say so.
    says(&mut window, "Fields, in the first 100 records");
    says(&mut window, "2000");
    let path = path_in(&window, "store.toml");
    type_in(
        &mut window,
        "Path of the new profile file",
        &path.display().to_string(),
    );
    press(&mut window, "Save and apply a new profile file");
    let started = Instant::now();
    while profile_of(&window, source).is_none() {
        window.settle();
        assert!(started.elapsed().as_secs() < 10, "{}", window.text());
    }
    let saved = must(std::fs::read_to_string(&path));
    assert!(saved.contains("name = \"time_taken\""), "{saved}");
    assert_eq!(profile_of(&window, source), Some(saved.clone()));
    // The drawer is back on the cards, and closed once applied.
    let text = window.text();
    assert!(!text.contains(&drawer_heading("web.log")), "{text}");
    // The profile is one of yours now.
    open_drawer(&mut window, "web.log");
    sampled(&mut window);
    let tree = Tree::of(&window.settle());
    let cards: Vec<String> = tree
        .all(eframe::egui::accesskit::Role::Button)
        .into_iter()
        .map(crate::accessible::name)
        .filter(|name| name.starts_with(COPY))
        .collect();
    assert_eq!(cards, [format!("{COPY}. 100 of 100 on the timeline")]);
}

#[test]
fn a_mistake_is_shown_at_its_field_with_the_key_and_each_edit_previews_again() {
    let (mut window, _) = drawer(30);
    owners_profile(&mut window, r"time-taken-ms=(?<taken>\d+)");
    let started = Instant::now();
    loop {
        let text = window.text();
        if text.contains("Mistake: ") && text.contains("`fields[0].pattern`") {
            break;
        }
        assert!(started.elapsed().as_secs() < 10, "{text}");
    }
    says(&mut window, "Correct the mistake to save.");
    type_in(
        &mut window,
        FIELD_PATTERN,
        r"time-taken-ms=(?<time_taken>\d+)",
    );
    let report = sampled(&mut window);
    assert_eq!(report.preview.totals.fields[0].values, 30);
    assert!(!window.text().contains("Mistake: "));
    // The same mistake in the text view is on its line.
    press(&mut window, "Text");
    focus(&mut window, "The profile as text");
    window.send(vec![key_with(Key::End, Modifiers::COMMAND)]);
    let late = "[[fields]]\nname = \"late\"\npattern = 'late'\n";
    window.act(vec![Event::Text(late.to_owned())]);
    let started = Instant::now();
    while !window.text().contains("is underlined: line") {
        assert!(started.elapsed().as_secs() < 10, "{}", window.text());
    }
    says(&mut window, "`fields[1].pattern`");
}

#[test]
fn two_edits_in_a_row_keep_the_answer_to_the_second() {
    let (mut window, _) = drawer(30);
    copy(&mut window, UTC);
    focus(&mut window, "Name");
    window.send(vec![key_with(Key::A, Modifiers::COMMAND)]);
    window.send(vec![Event::Text("First".to_owned())]);
    window.send(vec![key_with(Key::A, Modifiers::COMMAND)]);
    window.send(vec![Event::Text("Second".to_owned())]);
    assert_eq!(sampled(&mut window).preview.name, "Second");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(sampled(&mut window).preview.name, "Second");
}

#[test]
fn switching_to_the_text_and_back_keeps_the_text() {
    let (mut window, _) = drawer(20);
    copy(&mut window, UTC);
    press(&mut window, "Text");
    focus(&mut window, "The profile as text");
    window.send(vec![key_with(Key::End, Modifiers::COMMAND)]);
    window.act(vec![Event::Text("# mine\n".to_owned())]);
    press(&mut window, "Form");
    press(&mut window, "Text");
    says(&mut window, "# mine");
    // The copy keeps the comments of the built-in.
    says(&mut window, "# Built-in profile");
}

#[test]
fn closing_with_changes_asks_first() {
    let (mut window, source) = drawer(20);
    copy(&mut window, UTC);
    // Unchanged, it closes at once.
    window.act(vec![key(Key::Escape)]);
    says(&mut window, &drawer_heading("web.log"));
    assert!(!window.text().contains("New profile"));
    copy(&mut window, UTC);
    type_in(&mut window, "Name", "Mine");
    window.act(vec![key(Key::Escape)]);
    says(&mut window, "Discard your changes to this profile?");
    // Escape keeps editing.
    window.act(vec![key(Key::Escape)]);
    let text = window.text();
    assert!(!text.contains("Discard your changes"), "{text}");
    says(&mut window, "New profile, from a copy of");
    click(&mut window, "Cancel");
    says(&mut window, "Discard your changes to this profile?");
    click(&mut window, "Keep editing");
    says(&mut window, "New profile, from a copy of");
    click(&mut window, "Close");
    click(&mut window, "Discard changes");
    let text = window.text();
    assert!(!text.contains("New profile"), "{text}");
    says(&mut window, &drawer_heading("web.log"));
    assert_eq!(profile_of(&window, source), None, "nothing was applied");
}

#[test]
fn save_as_never_replaces_a_file_and_says_so() {
    let (mut window, _) = drawer(20);
    copy(&mut window, UTC);
    let path = path_in(&window, "web.log");
    let before = must(std::fs::read(&path));
    type_in(
        &mut window,
        "Path of the new profile file",
        &path.display().to_string(),
    );
    press(&mut window, "Save as… a new profile file");
    crate::live::wait_for(&mut window, "never overwrites anything");
    assert_eq!(must(std::fs::read(&path)), before);
    says(&mut window, "New profile, from a copy of");
}

#[test]
fn a_loaded_file_joins_your_profiles_and_a_bad_one_is_refused_with_its_key() {
    let (mut window, source) = drawer(20);
    let limits = ProfileLimits::default();
    let text = must(copy_profile_text(
        BuiltinProfile::GenericTextUtc.text(),
        &limits,
    ))
    .replace(COPY, "Store application log");
    let bad = text.replace("%Y-%m-%d", "%Q-%m-%d");
    let good_path = path_in(&window, "store.toml");
    let bad_path = path_in(&window, "bad.toml");
    must(std::fs::write(&good_path, &text));
    must(std::fs::write(&bad_path, &bad));
    click(&mut window, "Load a profile file…");
    says(&mut window, "Nothing is opened while you type.");
    window.act(vec![Event::Text(bad_path.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    crate::live::wait_for(&mut window, "Not loaded: ");
    says(&mut window, "`timestamp.format`");
    assert!(window.main.workbench().your_profiles().all().is_empty());
    type_in(
        &mut window,
        "Path of the profile file to load",
        &good_path.display().to_string(),
    );
    press(&mut window, "Load");
    crate::live::wait_for(&mut window, "Your profiles");
    sampled(&mut window);
    let mine = card(&mut window, "Store application log");
    assert!(mine.contains("20 of 20 on the timeline"), "{mine}");
    click(&mut window, "Apply");
    assert_eq!(profile_of(&window, source), Some(text));
}

#[test]
fn a_file_no_builtin_reads_leads_to_a_profile_made_for_it() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    window.size = vec2(1200.0, 1800.0);
    let lines: String = (0..12)
        .map(|n| format!("[agent-07] 24.12.2026 03:00:{n:02} step {n}/9 compile\n"))
        .collect();
    open(&mut window, "build.out", lines.as_bytes());
    open_drawer(&mut window, "build.out");
    crate::live::wait_for(&mut window, "No built-in profile reads a time");
    click(&mut window, "Make a profile for this file…");
    says(&mut window, "New profile, for this file, for build.out");
    let report = sampled(&mut window);
    assert_eq!(report.preview.name, "Profile for build.out");
    assert_eq!(report.preview.totals.records, 12, "every line is a record");
    says(&mut window, "[agent-07] 24.12.2026 03:00:00");
}

#[test]
fn in_the_smallest_window_the_editor_takes_the_width_and_tab_brings_each_control_into_view() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "web.log", &web_log(50, "Z"));
    window.size = vec2(sizes::MIN_WINDOW[0], sizes::MIN_WINDOW[1]);
    window.settle();
    open_drawer_by_keys(&mut window, "web.log");
    crate::live::wait_for(&mut window, " · Suggested");
    press(
        &mut window,
        &format!("Copy {UTC} as a new profile of your own"),
    );
    // The name has the keyboard, so the heading is scrolled away.
    crate::live::wait_for(&mut window, "Save and apply");
    press(&mut window, "Add a field");
    let mut reached = Vec::new();
    for _ in 0..120 {
        window.send(vec![key(Key::Tab)]);
        let output = window.settle();
        let now = focused(&output);
        let tree = Tree::of(&output);
        if let Some(bounds) = tree.focus_bounds() {
            let screen = Rect::from_min_size(Pos2::ZERO, window.size);
            assert!(screen.contains(bounds.center()), "{now} at {bounds:?}");
            assert!(focus_is_seen(&window, &output), "{now} is not seen");
        }
        // Round the whole window, back to where it started.
        if now == "Add a field" {
            break;
        }
        reached.push(now);
    }
    for name in [
        "Close the profile editor of web.log",
        "Text",
        "Cancel",
        "Name",
        "Time pattern, with a group named timestamp",
        FIELD_PATTERN,
        "Remove field 1",
        "Path of the new profile file",
    ] {
        let is = |one: &String| one == name || one.starts_with(&format!("{name}. "));
        assert!(reached.iter().any(is), "{name} in {reached:?}");
    }
    // The editor is over all of the width.
    let drawn = crate::support::texts(&window.settle());
    let path = drawn
        .iter()
        .find(|(_, text)| text == "Path of the new profile file");
    assert!(path.is_some_and(|(rect, _)| rect.min.x < 120.0), "{path:?}");
}

#[test]
fn in_a_wide_window_the_editor_takes_the_place_of_the_log() {
    let (mut window, _) = drawer(20);
    window.size = vec2(1200.0, 760.0);
    click_card(&mut window, UTC);
    copy(&mut window, UTC);
    let drawn = crate::support::texts(&window.settle());
    let heading = drawn
        .iter()
        .find(|(_, text)| text.starts_with("New profile, from a copy of"));
    // Beside the sidebar, not in a drawer on the right.
    assert!(
        heading.is_some_and(|(rect, _)| rect.min.x < 400.0),
        "{heading:?}"
    );
}
