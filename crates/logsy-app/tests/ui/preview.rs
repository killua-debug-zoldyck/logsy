//! The parser preview, opened from the setup drawer of a source with "Open
//! full preview" (before UI redesign phase 5, from the dialog "How sources
//! are read").

use std::time::Duration;

use eframe::egui::{Event, Key, Modifiers, ViewportId, vec2};
use logsy_parser::BuiltinProfile;

use crate::log_window::{Window, key, key_with, press};
use crate::setup_support::{click_card, drawer_heading, open_drawer};
use crate::support::{must, rotate, texts};
use crate::tabs::click_on;
use crate::timeline_room::{focused, walk_to};
use crate::timeline_support::{choice, choose, click, open, quick, says};

/// A time, a time that no calendar has, and one with a level of its own.
const MIXED: &str = "  before any time\n\
2026-13-01 09:00:00.000 INFO bad month\n\
2026-03-01 09:00:01.000 LOUD odd level\n\
2026-03-01 09:00:02.000 ERROR failed\n";

/// A window with `app.log` read as generic text in UTC, and the dialog open.
fn asked(contents: &str) -> Window {
    let mut window = Window::new();
    let source = open(&mut window, "app.log", contents.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    click_on_tab_bar(&mut window);
    window
}

/// Opens the drawer of `app.log`, in a window high enough for all of it.
fn click_on_tab_bar(window: &mut Window) {
    window.size = vec2(1200.0, 1800.0);
    open_drawer(window, "app.log");
    crate::live::wait_for(window, "Open full preview");
    window.settle();
}

fn previewed(contents: &str) -> Window {
    let mut window = asked(contents);
    click(&mut window, "Open full preview");
    window
}

#[test]
fn errors_and_totals_are_said_in_words() {
    let mut window = previewed(MIXED);
    for expected in [
        "Preview of app.log",
        "Profile: Generic timestamped text, from the start",
        "All 4 records.",
        "Timestamps: 2 read, 1 missing, 1 not in the format, 0 without a place in time.",
        "Levels: 2 read, 1 missing, 1 not known.",
        "1 record of lines before the first record start.",
        "time: no timestamp found",
        "level: none found",
        "level: the text is not a level that Logsy knows",
        "2026-03-01T09:00:02Z",
        "ERROR",
    ] {
        says(&mut window, expected);
    }
    // The exact error of the bad month, as the parser words it.
    says(
        &mut window,
        "time: the timestamp's month 13 is out of range",
    );
    // The first record is marked, and all of it is below the list.
    says(&mut window, "Record at line 1");
}

#[test]
fn a_time_without_a_zone_says_why_and_no_profile_is_chosen_by_previewing() {
    let mut window = Window::new();
    open(&mut window, "app.log", b"2026-03-01 09:00:00.000 INFO a\n");
    click_on_tab_bar(&mut window);
    crate::live::wait_for(&mut window, " · Suggested");
    click_card(&mut window, "Generic timestamped text");
    click(&mut window, "Open full preview");
    says(&mut window, "time zone");
    says(
        &mut window,
        "0 not in the format, 1 without a place in time.",
    );
    let sources = window.main.workbench().session().sources();
    assert_eq!(sources[0].reading().profile, None);
}

#[test]
fn back_and_escape_keep_what_was_entered() {
    let mut window = Window::new();
    open(&mut window, "app.log", MIXED.as_bytes());
    click_on_tab_bar(&mut window);
    crate::live::wait_for(&mut window, " · Suggested");
    click_card(&mut window, "Generic timestamped text");
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("+05:30".to_owned())]);
    click(&mut window, "Open full preview");
    says(&mut window, "Preview of app.log");
    click(&mut window, "Back");
    says(&mut window, &drawer_heading("app.log"));
    says(&mut window, "+05:30");
    // The sample stays, of what is entered.
    let sampled = window
        .main
        .workbench()
        .preview_state()
        .map(|one| one.source);
    assert!(sampled.is_some());
    click(&mut window, "Open full preview");
    window.act(vec![key(Key::Escape)]);
    says(&mut window, &drawer_heading("app.log"));
    says(&mut window, "+05:30");
    let reading = window.main.workbench().session().sources()[0].reading();
    assert_eq!(reading.time_zone, None, "nothing was applied");
}

#[test]
fn what_cannot_be_previewed_says_why() {
    let mut window = Window::new();
    open(&mut window, "app.log", b"2026-03-01 09:00:00.000 INFO a\n");
    click_on_tab_bar(&mut window);
    crate::live::wait_for(&mut window, " · Suggested");
    says(&mut window, "No profile is chosen");
    // Disabled, so it does nothing.
    click_on(&mut window, "Open full preview", 0);
    assert!(!window.text().contains("Preview of app.log"));
    click_card(&mut window, "Generic timestamped text");
    says(&mut window, "No line is marked.");
    click(&mut window, "From the marked line");
    let from = window.main.workbench().preview_state().map(|one| one.from);
    assert_eq!(from, Some(logsy_app::PreviewFrom::Start));
    click(&mut window, "Time zone");
    window.act(vec![Event::Text("Nowhere/Town".to_owned())]);
    let why = logsy_parser::SourceTimeZone::from_name("Nowhere/Town").err();
    says(
        &mut window,
        &why.map_or_else(String::new, |why| why.to_string()),
    );
}

#[test]
fn a_file_that_is_not_open_cannot_be_previewed() {
    let mut window = Window::new();
    let gone = window.folder.0.join("gone.log");
    window.main.open(&[gone]);
    window.settle();
    let source = window.main.workbench().session().sources()[0].id();
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    window.size = vec2(1200.0, 1800.0);
    open_drawer(&mut window, "gone.log");
    crate::live::wait_for(&mut window, "No sample: the file is not open");
}

#[test]
fn a_saved_profile_that_is_not_valid_says_key_line_and_column() {
    let mut window = Window::new();
    let source = open(&mut window, "app.log", b"10 a\n");
    let saved = logsy_app::ReadingChoice {
        profile: Some("schema_version = 1\nname = \"mine\"\nnothing = 1\n".to_owned()),
        ..Default::default()
    };
    choose(&mut window, source, saved);
    click_on_tab_bar(&mut window);
    crate::live::wait_for(&mut window, "No sample:");
    says(&mut window, "nothing");
    says(&mut window, "line 3");
    click(&mut window, "Open full preview");
    says(&mut window, "No preview:");
    says(&mut window, "line 3");
}

#[test]
fn it_starts_at_the_line_that_is_marked_in_the_log() {
    let mut window = Window::new();
    let lines: String = (0..5)
        .map(|n| format!("2026-03-01 09:00:0{n}.000 INFO line {n}\n"))
        .collect();
    let source = open(&mut window, "app.log", lines.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    // Marks the third line in the log.
    let at = crate::timeline_support::place(&mut window, "2026-03-01 09:00:02.000 INFO line 2");
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
    click_on_tab_bar(&mut window);
    click(&mut window, "From the marked line");
    click(&mut window, "Open full preview");
    says(&mut window, "from line 3");
    says(&mut window, "All 3 records.");
    says(&mut window, "Record at line 3");
}

#[test]
fn the_limit_and_an_empty_file_are_said() {
    let lines: String = (0..120)
        .map(|n| format!("2026-03-01 09:00:00.{n:03} INFO n\n"))
        .collect();
    let mut window = previewed(&lines);
    says(&mut window, "The first 100 records; there are more.");
    click(&mut window, "Back");
    click(&mut window, "Cancel");
    let mut window = previewed("");
    says(&mut window, "No records: there is nothing to read.");
}

#[test]
fn text_from_the_log_is_drawn_safely() {
    let mut window = previewed("2026-03-01 09:00:00.000 INFO a\u{202e}b\u{7}c\n");
    let drawn = texts(&window.settle());
    let raw = drawn
        .iter()
        .find(|(_, text)| text.contains('\u{202e}') || text.contains('\u{7}'));
    assert!(raw.is_none(), "{raw:?}");
    says(&mut window, "U+202E");
}

#[test]
fn a_replaced_file_is_said_to_be_stale() {
    let mut window = Window::with_config(quick());
    let source = open(&mut window, "app.log", MIXED.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    click_on_tab_bar(&mut window);
    click(&mut window, "Open full preview");
    assert!(!window.text().contains("since this preview"));
    rotate(&window.folder.0.join("app.log"), "another\n");
    crate::live::wait_for(&mut window, "since this preview");
    // What was read stays on screen.
    says(&mut window, "All 4 records.");
}

#[test]
fn closing_the_source_behind_it_says_so() {
    let mut window = previewed(MIXED);
    let session = window.main.workbench_mut().session_mut();
    let tabs: Vec<_> = session.tabs().iter().map(|tab| tab.id()).collect();
    for tab in tabs {
        session.close(tab);
    }
    // The drawer of a closed source closes, and its preview with it.
    let text = window.text();
    assert!(!text.contains("Preview of app.log"), "{text}");
    assert!(!text.contains(&drawer_heading("app.log")), "{text}");
    assert!(window.main.workbench().preview_state().is_none());
}

#[test]
fn by_keyboard_with_names_for_screen_readers() {
    let mut window = asked(MIXED);
    window.ctx.enable_accesskit();
    window.settle();
    let tab = key(Key::Tab);
    let full = "Open the full preview of app.log: records, fields and byte spans";
    walk_to(&mut window, tab.clone(), full, |_| true);
    window.act(vec![key(Key::Enter)]);
    let output = window.settle();
    assert_eq!(focused(&output), "Back");
    let names = |output: &eframe::egui::FullOutput| {
        let tree = must(
            output
                .platform_output
                .accesskit_update
                .as_ref()
                .ok_or("no tree"),
        );
        let labels = tree.nodes.iter().filter_map(|(_, node)| node.label());
        labels.map(str::to_owned).collect::<Vec<_>>()
    };
    window.send(vec![Event::PointerMoved(Default::default())]);
    let all = names(&window.settle());
    for expected in ["Parser preview", "Previewed records"] {
        assert!(
            all.iter().any(|name| name == expected),
            "{expected}: {all:?}"
        );
    }
    walk_to(&mut window, tab, "Previewed records", |_| true);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::ArrowDown)]);
    says(&mut window, "Record at line 3");
    // Enter picks nothing and leaves nothing.
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "Record at line 3");
    let back = key_with(Key::Tab, Modifiers::SHIFT);
    walk_to(&mut window, back, "Back", |_| true);
    window.act(vec![key(Key::Enter)]);
    assert_eq!(focused(&window.settle()), full);
}

#[test]
fn an_idle_preview_asks_for_no_frame() {
    let mut window = previewed(MIXED);
    window.settle();
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > Duration::from_secs(3_600));
}

#[test]
fn the_marked_record_shows_every_field_with_its_name() {
    let mut window = Window::new();
    let contents = b"2026-03-01 09:00:00.000 INFO took=5 who=ann\n  more\n";
    let source = open(&mut window, "app.log", contents);
    let text = BuiltinProfile::GenericText.text().to_owned();
    let mut saved = choice(BuiltinProfile::GenericText);
    saved.profile = Some(format!(
        "{text}\n[[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\S+)'\n\
         type = \"integer\"\n[[fields]]\nname = \"who\"\npattern = 'who=(?<who>\\S+)'\n\
         type = \"integer\"\n[[fields]]\nname = \"gone\"\npattern = 'gone=(?<gone>\\S+)'\n"
    ));
    choose(&mut window, source, saved);
    click_on_tab_bar(&mut window);
    click(&mut window, "Open full preview");
    for expected in [
        "Time: 2026-03-01T09:00:00Z",
        "Level: INFO",
        "It has 2 lines.",
        "Field took: 5",
        "Field gone: missing",
        "First line: 2026-03-01 09:00:00.000 INFO took=5 who=ann",
        "Field took: 1 with a value, 0 missing, 0 not of its type.",
        "Field who: 0 with a value, 0 missing, 1 not of its type.",
        "took=5",
        "gone: missing",
    ] {
        says(&mut window, expected);
    }
    says(&mut window, "Field who: the ");
}

/// Generic text where every line is a record, with a number and a name.
fn every_line() -> String {
    let text = BuiltinProfile::GenericText.text().replace('\r', "");
    let profile = text.split("[multiline]").next().unwrap_or_default();
    format!(
        "{profile}[[fields]]\nname = \"took\"\npattern = 'took=(?<took>\\S+)'\n\
         type = \"integer\"\n[[fields]]\nname = \"who\"\npattern = 'who=(?<who>\\S+)'\n"
    )
}

/// A window with the preview of `contents`, read by [`every_line`] in UTC.
fn previewed_with_fields(contents: &str, zone: Option<&str>) -> Window {
    let mut window = Window::new();
    let source = open(&mut window, "app.log", contents.as_bytes());
    let mut saved = choice(BuiltinProfile::GenericText);
    saved.profile = Some(every_line());
    saved.time_zone = zone.map(str::to_owned);
    choose(&mut window, source, saved);
    click_on_tab_bar(&mut window);
    click(&mut window, "Open full preview");
    window
}

#[test]
fn a_value_or_line_that_is_shortened_says_so_whatever_cut_it() {
    // Cut by the parser and by the read of the line; then only by the screen.
    for length in [3_000, 1_010] {
        for (start, before) in [("Field who: a", "who="), ("First line: ", "")] {
            let long = "a".repeat(length);
            let contents = format!("2026-03-01 09:00:00.000 INFO {before}{long}\n");
            let mut window = previewed_with_fields(&contents, Some("UTC"));
            let drawn = texts(&window.settle());
            let line = drawn.iter().find(|(_, text)| text.starts_with(start));
            let line = line.map_or("", |(_, text)| text.as_str());
            assert!(line.contains(" (cut"), "{length} {start}: {line:?}");
        }
    }
}

/// Four times that are read, one missing and two that no calendar has; four
/// levels that are read, one missing and two unknown; three numbers, four
/// lines without one and one that is none.
const UNEVEN: &str = "x\n\
2026-13-01 09:00:00.000 LOUD a\n\
2026-13-01 09:00:00.000 LOUD b\n\
2026-03-01 09:00:00.000 INFO took=1\n\
2026-03-01 09:00:00.000 INFO took=2\n\
2026-03-01 09:00:00.000 INFO took=3\n\
2026-03-01 09:00:00.000 INFO took=slow\n";

#[test]
fn each_total_is_said_of_its_own_kind() {
    let mut window = previewed_with_fields(UNEVEN, Some("UTC"));
    for expected in [
        "Timestamps: 4 read, 1 missing, 2 not in the format, 0 without a place in time.",
        "Levels: 4 read, 1 missing, 2 not known.",
        "Field took: 3 with a value, 3 missing, 1 not of its type.",
    ] {
        says(&mut window, expected);
    }
    let mut window = previewed_with_fields(UNEVEN, None);
    says(
        &mut window,
        "Timestamps: 0 read, 1 missing, 2 not in the format, 4 without a place in time.",
    );
}

#[test]
fn the_marked_record_says_where_each_thing_was_and_what_was_wrong() {
    let contents = "2026-13-01 09:00:00.000 LOUD took=slow who=ann\n\
                    2026-03-01 09:00:00.000 INFO took=5\n";
    let mut window = previewed_with_fields(contents, Some("UTC"));
    for expected in [
        "time: the timestamp's month 13 is out of range: \"2026-13-01 09:00:00.000\" \
         (23 bytes from byte 0)",
        "level: the text is not a level that Logsy knows: \"LOUD\" (4 bytes from byte 24)",
        ": \"slow\" (4 bytes from byte 34)",
        "Field who: ann (3 bytes from byte 43)",
    ] {
        says(&mut window, expected);
    }
    window.ctx.enable_accesskit();
    window.settle();
    walk_to(&mut window, key(Key::Tab), "Previewed records", |_| false);
    window.act(vec![key(Key::ArrowDown)]);
    for expected in [
        "Time: 2026-03-01T09:00:00Z (23 bytes from byte 47)",
        "Level: INFO (4 bytes from byte 71)",
        "Field took: 5 (1 byte from byte 81)",
    ] {
        says(&mut window, expected);
    }
}

/// Puts the mark on the line of the log that reads `text`.
fn mark_in_log(window: &mut Window, text: &str) {
    let at = crate::timeline_support::place(window, text);
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
}

#[test]
fn of_two_tabs_the_mark_of_the_one_shown_last_counts() {
    let lines: String = (1..=5)
        .map(|n| format!("2026-03-01 09:00:0{n}.000 INFO line {n}\n"))
        .collect();
    let mut window = Window::new();
    let source = open(&mut window, "app.log", lines.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    let first = window.main.workbench().session().tabs()[0].id();
    mark_in_log(&mut window, "2026-03-01 09:00:02.000 INFO line 2");
    let session = window.main.workbench_mut().session_mut();
    let second = must(session.another_tab(first)).unwrap_or(first);
    window.settle();
    window.act(vec![key(Key::Home)]);
    mark_in_log(&mut window, "2026-03-01 09:00:04.000 INFO line 4");
    let preview_from = |window: &mut Window, line: &str| {
        click_on_tab_bar(window);
        click(window, "From the marked line");
        click(window, "Open full preview");
        says(window, line);
        click(window, "Back");
        click(window, "Cancel");
    };
    preview_from(&mut window, "from line 4");
    window.main.workbench_mut().session_mut().activate(first);
    window.settle();
    preview_from(&mut window, "from line 2");
    window.main.workbench_mut().session_mut().activate(second);
    window.settle();
    preview_from(&mut window, "from line 4");
}

#[test]
fn the_preview_is_a_dialog_like_the_others_with_back_in_its_footer() {
    let mut window = previewed(MIXED);
    let drawn = texts(&window.settle());
    let place = |text: &str| {
        let found = drawn.iter().rfind(|(_, one)| one == text);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {text:?}: {drawn:?}"))
    };
    let (title, back) = (place("Parser preview"), place("Back"));
    let totals = place("All 4 records.");
    assert!(title.max.y < totals.min.y && totals.max.y < back.min.y);
    assert!(back.min.x > totals.max.x, "Back is not at the right");
}
