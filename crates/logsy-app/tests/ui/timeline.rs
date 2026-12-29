//! The unified timeline on screen: its rows, going to a line, what is
//! hidden or missing, and its filters.

use std::fs;
use std::time::Duration;

use eframe::egui::{Event, Key, Modifiers, Shape, ViewportId};
use logsy_app::{SearchInput, TextChange, TimelineFilterChange, TimelineStage, WorkbenchConfig};
use logsy_parser::{BuiltinProfile, TimelineCap, TimelineConfig};

use crate::log_window::{Window, key, key_with, rows, wheel};
use crate::support::{append, must, rotate, texts};
use crate::tabs::click_on;
use crate::timeline_support::{
    built, choice, choose, click, open, quick, says, show_filters, show_timeline, timeline_rows,
    two_logs,
};

/// The timeline of two logs of ten events each, on screen.
fn window_with_timeline() -> Window {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 10);
    show_timeline(&mut window);
    window
}

/// Types into the empty field that shows `hint`.
fn field(window: &mut Window, hint: &str, text: &str) {
    click(window, hint);
    window.send(vec![Event::Text(text.to_owned())]);
    window.settle();
}

#[test]
fn ctrl_t_shows_the_events_of_all_logs_by_time() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    let output = show_timeline(&mut window);
    let shown = timeline_rows(&output);
    assert!(shown.len() > 5 && shown.len() < 40, "{shown:?}");
    assert_eq!(
        shown[..2],
        [
            "2026-03-01T09:00:00.000Z | a.log | INFO | 2026-03-01 09:00:00.000 INFO text 0",
            concat!(
                "2026-03-01T09:00:01.000Z | b.log | INFO | ",
                r#"{"timestamp":"2026-03-01T09:00:01.000Z","level":"INFO","message":"json 0"}"#
            ),
        ]
    );
    says(&mut window, "Times are UTC");
    says(&mut window, "1,000 entries");
}

#[test]
fn the_analyze_menu_shows_the_timeline() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 20);
    crate::tabs::use_menu(&mut window, "Analyze", "Timeline");
    let output = built(&mut window);
    assert!(!timeline_rows(&output).is_empty());
}

#[test]
fn only_the_rows_in_view_are_drawn_and_read() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    let output = show_timeline(&mut window);
    let shown = timeline_rows(&output).len();
    let timeline = window.main.workbench().timeline();
    let read = timeline.map(|one| (0..1000).filter(|row| one.text(*row).is_some()).count());
    assert_eq!(read, Some(shown));
    let mut events = wheel(-1.0, eframe::egui::Modifiers::NONE);
    events[0] = Event::PointerMoved(eframe::egui::pos2(500.0, 500.0));
    window.send(events);
    let next = timeline_rows(&window.settle());
    assert!(next[0].contains("2026-03-01T09:00:03.000Z"), "{next:?}");
}

#[test]
fn enter_and_a_click_go_to_the_line_of_the_event() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    // The fourth row is line 2 of b.log.
    for _ in 0..4 {
        window.send(vec![key(Key::ArrowDown)]);
    }
    let shown = window.act(vec![key(Key::Enter)]);
    let marked = |window: &mut Window| {
        let view = window.main.workbench_mut().view()?;
        let caret = view.selection()?.active();
        Some(view.rows.row_with(caret)?.text().to_owned())
    };
    assert!(marked(&mut window).is_some_and(|text| text.contains("json 1\"")));
    assert!(shown.iter().any(|(number, _)| *number == 2), "{shown:?}");

    // The tab of the timeline.
    click_on(&mut window, "Timeline", 0);
    built(&mut window);
    click(&mut window, "2026-03-01 09:00:04.000 ERROR text 2");
    assert!(marked(&mut window).is_some_and(|text| text.ends_with("text 2")));
    assert!(!rows(&window.settle()).is_empty());
}

#[test]
fn an_untimed_line_is_shown_and_counted_as_such() {
    let mut window = Window::new();
    let a = open(
        &mut window,
        "a.log",
        b"no time here\n2026-03-01 09:00:00.000 INFO one\n",
    );
    choose(&mut window, a, choice(BuiltinProfile::GenericText));
    let output = show_timeline(&mut window);
    let shown = timeline_rows(&output);
    assert_eq!(shown[0], "no time | a.log | no time here");
    says(&mut window, "1 event without a usable time");
}

#[test]
fn a_grown_file_is_said_and_can_be_built_again() {
    let (mut window, ..) = two_logs(quick(), 10);
    show_timeline(&mut window);
    let path = window.folder.0.join("a.log");
    append(&path, b"2026-03-01 09:10:00.000 INFO later\n");
    crate::live::wait_for(&mut window, "a.log has grown since");
    says(&mut window, "20 entries");
    click(&mut window, "Build again");
    built(&mut window);
    says(&mut window, "21 entries");
    assert!(!window.text().contains("has grown"));
}

#[test]
fn rows_of_a_replaced_file_say_so_and_lead_nowhere() {
    let (mut window, ..) = two_logs(quick(), 10);
    show_timeline(&mut window);
    rotate(&window.folder.0.join("a.log"), "another file\n");
    crate::live::wait_for(&mut window, "a.log was rotated, truncated or replaced");
    let shown = timeline_rows(&window.settle());
    assert_eq!(
        shown[0],
        "2026-03-01T09:00:00.000Z | a.log | INFO | from the old file"
    );
    click(&mut window, "from the old file");
    says(&mut window, "Not gone to:");
    says(&mut window, "Times are UTC");
}

#[test]
fn a_reached_cap_and_a_missing_file_are_said() {
    let timeline = TimelineConfig {
        cap: must(TimelineCap::new(5)),
        ..TimelineConfig::default()
    };
    let (mut window, ..) = two_logs(
        WorkbenchConfig {
            timeline,
            ..WorkbenchConfig::default()
        },
        10,
    );
    let gone = window.folder.0.join("gone.log");
    window.main.open(&[gone]);
    window.settle();
    show_timeline(&mut window);
    says(
        &mut window,
        "Showing the first 5 of 20 events — narrow the time range or the filters.",
    );
    says(
        &mut window,
        "gone.log is not in the timeline: it is not open",
    );
}

#[test]
fn a_source_without_a_profile_is_named_and_hostile_text_is_made_safe() {
    let mut window = Window::new();
    let a = open(
        &mut window,
        "a.log",
        "2026-03-01 09:00:00.000 INFO \x1b[31m\u{202e}bad\n".as_bytes(),
    );
    open(&mut window, "other.log", b"x\n");
    choose(&mut window, a, choice(BuiltinProfile::GenericText));
    let output = show_timeline(&mut window);
    let shown = timeline_rows(&output);
    assert!(shown[0].contains("ESC[31m"), "{shown:?}");
    assert!(!shown[0].contains('\u{202e}'), "{shown:?}");
    says(
        &mut window,
        "other.log is not in the timeline: no profile is chosen for it",
    );
}

#[test]
fn each_filter_says_what_it_hides() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 20);
    show_timeline(&mut window);
    show_filters(&mut window);
    // b.log off, and INFO off.
    click_on(&mut window, "b.log", 1);
    click(&mut window, "info");
    field(&mut window, "From (UTC)", "2026-03-01 09:00:02");
    field(&mut window, "Text in the event", "text 1");
    click(&mut window, "Apply filters");
    built(&mut window);
    says(&mut window, "Hidden by the source filter: 20");
    says(&mut window, "by the time filter: 1");
    says(&mut window, "by the severity filter: 4");
    says(&mut window, "by the text filter:");
    let shown = timeline_rows(&window.settle());
    assert!(shown.iter().all(|row| row.contains("text 1")), "{shown:?}");

    click(&mut window, "Clear filters");
    built(&mut window);
    says(&mut window, "40 entries");
    assert!(!window.text().contains("Hidden by"));
}

#[test]
fn what_is_no_time_is_said_and_nothing_is_built() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 5);
    show_timeline(&mut window);
    show_filters(&mut window);
    field(&mut window, "From (UTC)", "yesterday");
    click(&mut window, "Apply filters");
    says(&mut window, "\"yesterday\" is not a time");
    says(&mut window, "10 entries");
}

#[test]
fn a_saved_text_filter_is_said_and_can_be_cleared() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 5);
    show_timeline(&mut window);
    // As after a restore: the form has not seen the text.
    let input = SearchInput {
        text: "text 3".to_owned(),
        ..SearchInput::default()
    };
    window
        .main
        .workbench_mut()
        .set_timeline_filter(TimelineFilterChange {
            text: TextChange::Set(input),
            ..TimelineFilterChange::default()
        });
    built(&mut window);
    says(&mut window, "1 entry");
    says(&mut window, "A saved text filter is on.");
    // Applying the other filters keeps it.
    click(&mut window, "Apply filters");
    built(&mut window);
    says(&mut window, "1 entry");
    click(&mut window, "Clear text filter");
    built(&mut window);
    says(&mut window, "10 entries");
}

#[test]
fn the_place_is_kept_in_time_and_shown_again() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    window.main.workbench_mut().set_timeline_at(300);
    window.main.workbench_mut().build_timeline_now();
    let shown = timeline_rows(&built(&mut window));
    assert!(
        shown[0].starts_with("2026-03-01T09:05:00.000Z"),
        "{shown:?}"
    );
}

#[test]
fn building_can_be_cancelled() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 200_000);
    let t = crate::log_window::key_with(Key::T, eframe::egui::Modifiers::CTRL);
    window.send(vec![t]);
    let output = window.send(Vec::new());
    let cancel = texts(&output)
        .into_iter()
        .find(|(_, text)| text == "Cancel");
    let at = match cancel {
        Some((rect, _)) => rect.center(),
        None => panic!("no Cancel: {}", crate::support::all_text(&output)),
    };
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![crate::log_window::press(at, true)]);
    window.send(vec![crate::log_window::press(at, false)]);
    built(&mut window);
    let stage = window
        .main
        .workbench()
        .timeline()
        .map(|one| one.stage().clone());
    assert_eq!(stage, Some(TimelineStage::Cancelled));
    says(&mut window, "Building was cancelled.");
}

#[test]
fn an_idle_timeline_asks_for_no_frame() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > Duration::from_secs(3_600));
}

#[test]
fn scrolling_moves_the_place_that_is_kept() {
    let (mut window, ..) = two_logs(WorkbenchConfig::default(), 500);
    show_timeline(&mut window);
    window.send(vec![key(Key::End)]);
    let shown = timeline_rows(&window.settle());
    let top = shown.first().cloned().unwrap_or_default();
    click(&mut window, "Build again");
    let again = timeline_rows(&built(&mut window));
    assert_eq!(again.first(), Some(&top));
}

#[test]
fn enter_in_a_filter_field_picks_no_row() {
    let mut window = window_with_timeline();
    window.act(vec![key(Key::ArrowDown)]);
    show_filters(&mut window);
    field(&mut window, "From (UTC)", "yesterday");
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "is not a time");
    says(&mut window, "Times are UTC.");
    let text = window.text();
    assert!(text.contains("YYYY-MM-DD"), "{text}");
}

#[test]
fn enter_in_the_field_of_a_workspace_path_picks_no_row() {
    let mut window = window_with_timeline();
    window.act(vec![key(Key::ArrowDown)]);
    let save = Modifiers {
        shift: true,
        ..Modifiers::CTRL
    };
    window.act(vec![key_with(Key::S, save)]);
    let path = window.folder.0.join("saved.logsy");
    window.act(vec![Event::Text(path.display().to_string())]);
    window.act(vec![key(Key::Enter)]);
    says(&mut window, "Times are UTC.");
}

/// Keeps a part of the file from being read, which Windows does while another
/// handle holds it locked.
fn lock(window: &Window, name: &str) -> fs::File {
    let holder = must(fs::File::open(window.folder.0.join(name)));
    must(holder.lock());
    holder
}

#[test]
fn a_source_that_could_not_be_read_to_its_end_is_said() {
    let (mut window, _, _) = two_logs(WorkbenchConfig::default(), 10);
    let _holder = lock(&window, "b.log");
    show_timeline(&mut window);
    says(&mut window, "b.log could not be read to its end");
}

#[test]
fn a_row_that_cannot_be_read_says_so() {
    let (mut window, _, _) = two_logs(WorkbenchConfig::default(), 100);
    show_timeline(&mut window);
    let _holder = lock(&window, "a.log");
    // Rows whose text was not read yet.
    window.act(vec![key(Key::End)]);
    let shown = timeline_rows(&window.settle());
    assert!(
        shown.iter().any(|row| row.contains("cannot be read: ")),
        "{shown:?}"
    );
}

#[test]
fn an_event_out_of_the_order_of_its_file_is_marked_and_counted() {
    let mut window = Window::new();
    let lines = "2026-03-01 10:00:00.000 INFO late\n2026-03-01 09:00:00.000 INFO early\n";
    let source = open(&mut window, "c.log", lines.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    let shown = timeline_rows(&show_timeline(&mut window));
    assert!(
        shown.iter().any(|row| row.contains("(out of order)")),
        "{shown:?}"
    );
    says(&mut window, "1 event stands out of the order of its file.");
}

#[test]
fn a_long_first_line_is_cut_with_a_sign() {
    let mut window = Window::new();
    let line = format!("2026-03-01 09:00:00.000 INFO {}\n", "long ".repeat(100));
    let source = open(&mut window, "c.log", line.as_bytes());
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    let output = show_timeline(&mut window);
    let is_cut = output.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, Shape::Text(text)
            if text.galley.elided && text.galley.text().contains("long long"))
    });
    assert!(is_cut);
}

#[test]
fn a_wrong_expression_is_said_in_one_line() {
    let mut window = window_with_timeline();
    click(&mut window, "Regex");
    field(&mut window, "Text in the event", "(open");
    window.act(vec![key(Key::Enter)]);
    built(&mut window);
    let text = window.text();
    assert!(text.contains("is not valid: regex parse error"), "{text}");
    assert!(!text.contains("\u{240a}") && !text.contains("LF"), "{text}");
}

#[test]
fn the_rows_are_a_table_under_the_names_of_its_columns() {
    let mut window = window_with_timeline();
    let drawn = texts(&window.settle());
    let place_of = |text: &str| {
        let found = drawn.iter().find(|(_, one)| one == text);
        found
            .map(|(rect, _)| *rect)
            .unwrap_or_else(|| panic!("no {text:?}"))
    };
    let headings = place_of("Time (UTC)");
    // Whole seconds are written to the millisecond, as the others are, so
    // that the sources start at one edge.
    let sources: Vec<f32> = drawn
        .iter()
        .filter(|(_, text)| text == "a.log" || text == "b.log")
        .filter(|(rect, _)| rect.min.y > headings.max.y)
        .map(|(rect, _)| rect.min.x)
        .collect();
    assert!(sources.len() >= 4, "{sources:?}");
    assert!(sources.iter().all(|x| *x == sources[0]), "{sources:?}");
    assert_eq!(
        place_of("Source").min.x,
        sources[0],
        "the heading is not over its column"
    );
}

#[test]
fn the_text_filter_comes_first_and_the_others_are_said_in_one_line() {
    let mut window = window_with_timeline();
    let text = window.text();
    assert!(text.contains("Text in the event"), "{text}");
    assert!(!text.contains("From (UTC)"), "the times are shown at first");
    says(&mut window, "All sources · all levels · any time");
    show_filters(&mut window);
    click_on(&mut window, "b.log", 1);
    click(&mut window, "trace");
    field(&mut window, "From (UTC)", "2026-03-01 09:00");
    says(
        &mut window,
        "1 of 2 sources · 6 of 7 levels · from 2026-03-01 09:00",
    );
    click(&mut window, "Hide");
    assert!(!window.text().contains("From (UTC)"));
}
