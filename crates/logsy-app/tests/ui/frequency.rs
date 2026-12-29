//! The Events chart on screen: the numbers of the selected bucket,
//! keys, notes and options. Showing it above the log, its sizes and "Go to"
//! are in `events_area`.

use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, ViewportId};
use logsy_app::FrequencyStage;
use logsy_parser::BuiltinProfile;

use crate::accessible::{Tree, name, reached_by_tab};
use crate::log_window::{Window, key, key_with};
use crate::support::{all_text, append};
use crate::timeline_support::{choice, choose, click, open, says, two_logs};

/// Ctrl + E, and waits for the count.
pub fn show_events(window: &mut Window) {
    window.send(vec![key_with(Key::E, Modifiers::CTRL)]);
    counted(window);
}

/// Waits until the count has ended and nothing changes.
pub fn counted(window: &mut Window) {
    let started = Instant::now();
    loop {
        let output = window.settle();
        let ended = window.main.workbench().frequency().is_some_and(|one| {
            !matches!(
                one.stage(),
                FrequencyStage::Waiting | FrequencyStage::Counting
            )
        });
        if ended {
            window.settle();
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no count: {}",
            all_text(&output)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The two logs of 500 events: 200 buckets of 5 s from 09:00:00, each with
/// three or two text events (INFO, WARN, ERROR, DEBUG in turn) and two or
/// three JSON events (INFO).
pub fn events_window() -> Window {
    let (mut window, ..) = two_logs(crate::timeline_support::fine(), 500);
    window.ctx.enable_accesskit();
    show_events(&mut window);
    window
}

/// Grows the strip into the full chart, with its options.
pub fn expand(window: &mut Window) {
    click(window, "Expand");
    says(window, "Shrink");
}

/// Gives the plot the keyboard with a click.
pub fn focus_plot(window: &mut Window) {
    let plot = Tree::of(&window.settle()).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("the plot is nowhere");
    };
    let at = eframe::egui::pos2(plot.x0 as f32 + 3.0, ((plot.y0 + plot.y1) / 2.0) as f32);
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![crate::log_window::press(at, true)]);
    window.send(vec![crate::log_window::press(at, false)]);
    window.settle();
}

#[test]
fn without_a_profile_the_dialog_asks_how_sources_are_read() {
    let mut window = Window::with_config(crate::timeline_support::quick());
    open(&mut window, "a.log", b"2026-03-01 09:00:00.000 INFO a\n");
    window.send(vec![key_with(Key::E, Modifiers::CTRL)]);
    says(
        &mut window,
        "A file that is not read is left out of the timeline and charts.",
    );
    let stage = window
        .main
        .workbench()
        .frequency()
        .map(|one| one.stage().clone());
    assert_eq!(stage, Some(FrequencyStage::Waiting));
}

#[test]
fn arrows_move_bucket_to_bucket_and_the_numbers_follow() {
    let mut window = events_window();
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(
        &mut window,
        "Bucket 1 of 200: 2026-03-01 09:00:00 to 09:00:05 UTC",
    );
    // 09:00:00, :02, :04 in the text log, :01 and :03 in the JSON one.
    says(
        &mut window,
        "5 events: Critical 0, Error 1, Warning 1, Information 3, Debug 0, Trace 0, no level 0",
    );
    window.send(vec![key(Key::ArrowRight)]);
    says(
        &mut window,
        "Bucket 2 of 200: 2026-03-01 09:00:05 to 09:00:10 UTC",
    );
    says(
        &mut window,
        "5 events: Critical 0, Error 0, Warning 0, Information 4, Debug 1, Trace 0, no level 0",
    );
    window.send(vec![key(Key::End)]);
    says(&mut window, "Bucket 200 of 200");
    window.send(vec![key(Key::ArrowRight)]);
    says(&mut window, "Bucket 200 of 200");
    // A stretch sums its buckets.
    window.send(vec![key(Key::Home)]);
    window.send(vec![key_with(Key::ArrowRight, Modifiers::SHIFT)]);
    says(
        &mut window,
        "Buckets 1 to 2 of 200: 2026-03-01 09:00:00 to 09:00:10 UTC",
    );
    says(
        &mut window,
        "10 events: Critical 0, Error 1, Warning 1, Information 7",
    );
    // The plot says the same.
    let tree = Tree::of(&window.settle());
    let plot = tree.one(Role::Figure);
    assert_eq!(name(plot), "Events per time bucket");
    let value = plot.value().unwrap_or_default();
    assert!(value.starts_with("Buckets 1 to 2 of 200"), "{value}");
}

#[test]
fn the_plot_sums_up_the_whole_chart_and_the_buckets_in_view() {
    let mut window = events_window();
    let summary = |window: &mut Window| {
        let tree = Tree::of(&window.settle());
        tree.one(Role::Figure)
            .description()
            .unwrap_or_default()
            .to_owned()
    };
    // Before any bucket is chosen.
    let whole = summary(&mut window);
    assert!(
        whole.starts_with(
            "1,000 events in 200 buckets of 5 s. In view: Buckets 1 to 200 of 200: \
             2026-03-01 09:00:00 to 09:16:40 UTC. 1,000 events: Critical 0, "
        ),
        "{whole}"
    );
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.send(vec![key(Key::Plus)]);
    let zoomed = summary(&mut window);
    assert!(
        zoomed.contains("In view: Buckets 1 to 100 of 200: 2026-03-01 09:00:00 to 09:08:20 UTC"),
        "{zoomed}"
    );
    assert!(
        zoomed.starts_with("1,000 events in 200 buckets of 5 s."),
        "{zoomed}"
    );
}

#[test]
fn zoom_pan_and_the_whole_chart_follow_the_keys() {
    let mut window = events_window();
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    let shown = |window: &Window| {
        window
            .main
            .workbench()
            .frequency()
            .map(|one| one.window().range())
    };
    window.send(vec![key(Key::Plus)]);
    window.settle();
    assert_eq!(shown(&window), Some(0..100));
    window.send(vec![key(Key::Plus)]);
    window.settle();
    assert_eq!(shown(&window), Some(0..50));
    window.send(vec![key(Key::PageDown)]);
    window.settle();
    assert_eq!(shown(&window), Some(50..100));
    // The view follows the cursor.
    window.send(vec![key(Key::End)]);
    window.settle();
    assert_eq!(shown(&window), Some(150..200));
    window.send(vec![key(Key::Minus)]);
    window.settle();
    assert_eq!(shown(&window), Some(100..200));
    window.send(vec![key(Key::Num0)]);
    window.settle();
    assert_eq!(shown(&window), Some(0..200));
    // Tab leaves the plot.
    window.send(vec![key(Key::Tab)]);
    let tree = Tree::of(&window.settle());
    assert_ne!(tree.focus().0, Role::Figure);
}

#[test]
fn count_this_range_counts_the_buckets_in_view() {
    let mut window = events_window();
    expand(&mut window);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    for _ in 0..3 {
        window.send(vec![key(Key::Plus)]);
    }
    window.settle();
    // 25 buckets of 5 s: 125 s, now in buckets of 1 s.
    click(&mut window, "Count this range");
    counted(&mut window);
    says(&mut window, "125 events in 125 buckets of 1 s.");
    let range = window
        .main
        .workbench()
        .frequency()
        .and_then(|one| one.time_range(0..125));
    assert_eq!(
        range.map(|range| range.start().to_string()).as_deref(),
        Some("2026-03-01T09:00:00Z")
    );
    says(
        &mut window,
        "Whole time › 2026-03-01 09:00:00 to 09:02:05 UTC.",
    );
    click(&mut window, "Whole time");
    counted(&mut window);
    says(&mut window, "1,000 events in 200 buckets of 5 s.");
    says(&mut window, "Whole time.");
}

#[test]
fn hover_names_the_bucket_under_the_pointer() {
    let mut window = events_window();
    let plot = Tree::of(&window.settle()).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("no plot");
    };
    let at = eframe::egui::pos2(plot.x0 as f32 + 2.0, ((plot.y0 + plot.y1) / 2.0) as f32);
    window.send(vec![Event::PointerMoved(at)]);
    says(
        &mut window,
        "Under the pointer: 2026-03-01 09:00:00 to 09:00:05 UTC: 5 events",
    );
    // Away from the plot, it is gone.
    window.send(vec![Event::PointerGone]);
    let text = window.text();
    assert!(!text.contains("Under the pointer"), "{text}");
}

#[test]
fn notes_say_what_is_not_in_the_counts() {
    let (mut window, ..) = two_logs(crate::timeline_support::quick(), 20);
    let path = window.folder.0.join("c.log");
    window.log("c.log", b"no time here\n2026-03-01 09:00:00.000 INFO x\n");
    window.main.open(&[path]);
    window.settle();
    let session = window.main.workbench().session();
    let c = session
        .sources()
        .iter()
        .find(|one| one.label() == "c.log")
        .map(|one| one.id());
    if let Some(c) = c {
        choose(&mut window, c, choice(BuiltinProfile::GenericText));
    }
    open(&mut window, "plain.log", b"x\n");
    show_events(&mut window);
    says(&mut window, "1 event has no time that can be placed");
    says(
        &mut window,
        "plain.log is not counted: no profile is chosen",
    );
    // The text log grows: said, the numbers stay.
    let grown = window.folder.0.join("a.log");
    append(&grown, b"2026-03-01 09:00:50.000 INFO later\n");
    let started = Instant::now();
    loop {
        let text = all_text(&window.settle());
        if text.contains("a.log has grown since; count again to include it.") {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{text}");
        std::thread::sleep(Duration::from_millis(5));
    }
    says(&mut window, "41 events in ");
}

#[test]
fn tab_reaches_every_control_and_shows_focus() {
    let mut window = events_window();
    expand(&mut window);
    focus_plot(&mut window);
    let reached = reached_by_tab(&mut window);
    let names: Vec<_> = reached.iter().map(|(_, name)| name.as_str()).collect();
    for expected in [
        "Events per time bucket",
        "Count again",
        "How sources are read",
        "Count events that match this text",
        "Regex",
        "Match case",
        "Whole word",
        "Count with these options",
        "Count this range",
        "Range…",
        "Export…",
        "Shrink the Events chart to a strip",
        "Hide the Events chart",
        "Height of the Events chart: Up and Down change it",
    ] {
        assert!(names.contains(&expected), "{expected} is not in {names:?}");
    }
}

#[test]
fn enter_in_a_field_counts_and_does_not_move_the_cursor() {
    let mut window = events_window();
    expand(&mut window);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.settle();
    click(&mut window, "Count events that match");
    window.send(vec![Event::Text("WARN".to_owned())]);
    window.send(vec![key(Key::Enter)]);
    counted(&mut window);
    says(&mut window, "of them match the query.");
    let cursor = window
        .main
        .workbench()
        .frequency()
        .and_then(|one| one.selection().cursor());
    assert_eq!(cursor, None, "a new count starts without a cursor");
    let has = window
        .main
        .workbench()
        .frequency()
        .is_some_and(|one| one.has_query());
    assert!(has);
}

#[test]
fn hostile_names_and_queries_are_shown_safely() {
    let mut window = Window::with_config(crate::timeline_support::quick());
    // Left out, so its name is in a note.
    open(&mut window, "evil\u{202e}gol.txt.log", b"x\n");
    let source = open(&mut window, "b.log", b"2026-03-01 09:00:00.000 INFO a\n");
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    window.ctx.enable_accesskit();
    show_events(&mut window);
    window
        .main
        .workbench_mut()
        .set_frequency_choice(logsy_app::FrequencyChoice {
            query: Some(logsy_app::SearchInput {
                text: "\u{202e}\u{0000}x".to_owned(),
                ..logsy_app::SearchInput::default()
            }),
            ..logsy_app::FrequencyChoice::default()
        });
    counted(&mut window);
    // The query is in the numbers of a bucket.
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    says(&mut window, "Query \"");
    says(&mut window, "gol.txt.log is not counted");
    expand(&mut window);
    let output = window.settle();
    let bad: Vec<_> = crate::support::texts(&output)
        .into_iter()
        .map(|(_, text)| text)
        .filter(|text| text.contains(['\u{202e}', '\u{0007}', '\u{0000}']))
        .collect();
    // The field of the expanded chart keeps what was typed in it, as any
    // field does; nothing else shows it as it is.
    assert_eq!(bad, ["\u{202e}\0x"]);
}

#[test]
fn an_idle_chart_asks_for_no_frame() {
    let mut window = events_window();
    let output = window.send(Vec::new());
    let viewport = &output.viewport_output[&ViewportId::ROOT];
    assert!(viewport.repaint_delay > Duration::from_secs(3_600));
}

#[test]
fn the_keys_of_the_plot_do_nothing_behind_a_dialog() {
    let mut window = events_window();
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window.settle();
    click(&mut window, "How sources are read");
    says(&mut window, "Apply");
    for pressed in [Key::ArrowRight, Key::End, Key::Plus] {
        window.send(vec![key(pressed)]);
    }
    window.settle();
    let active = window.main.workbench().frequency();
    assert_eq!(active.and_then(|one| one.selection().cursor()), Some(0));
    assert_eq!(active.map(|one| one.window().range()), Some(0..200));
}

#[test]
fn expanded_the_plot_takes_the_width_and_the_numbers_are_under_it() {
    let mut window = events_window();
    expand(&mut window);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    let output = window.settle();
    let plot = Tree::of(&output).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("the plot is nowhere");
    };
    let drawn = crate::support::texts(&output);
    let bucket = drawn
        .iter()
        .find(|(_, text)| text.starts_with("Bucket 1 of 200"))
        .map(|(rect, _)| *rect);
    let Some(bucket) = bucket else {
        panic!("no numbers: {drawn:?}");
    };
    assert!(
        f64::from(bucket.min.y) > plot.y1,
        "the numbers are beside the plot"
    );
    let width = f64::from(window.size.x);
    assert!(
        plot.x1 > width - 60.0,
        "the plot ends at {} of {width}",
        plot.x1
    );
}

#[test]
fn the_window_counts_in_fewer_wider_buckets_so_that_patterns_read() {
    let (mut window, ..) = two_logs(crate::timeline_support::quick(), 500);
    window.ctx.enable_accesskit();
    show_events(&mut window);
    expand(&mut window);
    // 1,000 s: 200 buckets of 5 s, 100 of 10 s, 67 of 15 s.
    says(&mut window, "1,000 events in 67 buckets of 15 s.");
    let plot = Tree::of(&window.settle()).one(Role::Figure).bounds();
    let Some(plot) = plot else {
        panic!("the plot is nowhere");
    };
    let bar = (plot.x1 - plot.x0) / 67.0;
    assert!(bar >= 12.0, "bars of {bar} px");
}
