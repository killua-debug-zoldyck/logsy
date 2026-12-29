//! The preview with many sources and in the smallest window.

use eframe::egui::{Key, vec2};
use logsy_parser::BuiltinProfile;

use crate::log_window::{Window, key};
use crate::setup_support::{open_drawer, open_drawer_by_keys};
use crate::timeline_room::{focused, seen, walk_to};
use crate::timeline_support::{choice, choose, click, says, text_log};

#[test]
fn with_37_sources_in_the_smallest_window_it_is_reached_and_seen() {
    let mut window = Window::new();
    let paths: Vec<_> = (0..37)
        .map(|n| window.log(&format!("s{n:02}.log"), &text_log(30)))
        .collect();
    window.main.open(&paths);
    window.settle();
    let session = window.main.workbench().session();
    let sources: Vec<_> = session.sources().iter().map(|one| one.id()).collect();
    for source in sources {
        choose(&mut window, source, choice(BuiltinProfile::GenericText));
    }
    window.size = vec2(480.0, 320.0);
    window.ctx.enable_accesskit();
    window.settle();
    open_drawer_by_keys(&mut window, "s08.log");
    let name = "Open the full preview of s08.log: records, fields and byte spans";
    walk_to(&mut window, key(Key::Tab), name, |_| true);
    window.act(vec![key(Key::Enter)]);
    let output = window.settle();
    assert_eq!(focused(&output), "Back");
    let shown = seen(&window, &output);
    // A short window has no line for the purpose, which names the source.
    for expected in ["Back", "Parser preview", "All 30 records."] {
        assert!(
            shown.iter().any(|text| text == expected),
            "{expected}: {shown:?}"
        );
    }
    // The dialog's header and footer take about 80 of the 320; two rows
    // are left between the totals and the record, and the list scrolls.
    let rows = shown.iter().filter(|text| text.starts_with("line "));
    assert!(rows.count() >= 2, "{shown:?}");
    assert!(
        shown.iter().any(|text| text == "Record at line 1"),
        "{shown:?}"
    );
    // Every line of the totals and of the record is reached and seen.
    let last = "First line: 2026-03-01 09:00:00.000 INFO text 0";
    walk_to(&mut window, key(Key::Tab), last, |_| true);
    walk_to(&mut window, key(Key::Tab), "Back", |_| true);
    // And the place in the drawer is kept.
    window.act(vec![key(Key::Enter)]);
    let output = window.settle();
    assert_eq!(focused(&output), name);
    says(&mut window, "How s08.log is read");
}

#[test]
fn the_marked_record_stays_in_view_when_the_window_gets_smaller() {
    let mut window = Window::new();
    let source = crate::timeline_support::open(&mut window, "a.log", &text_log(30));
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    window.size = vec2(1200.0, 1500.0);
    open_drawer(&mut window, "a.log");
    click(&mut window, "Open full preview");
    window.ctx.enable_accesskit();
    window.settle();
    walk_to(&mut window, key(Key::Tab), "Previewed records", |_| false);
    window.size = vec2(1000.0, 700.0);
    window.settle();
    for _ in 0..12 {
        window.act(vec![key(Key::ArrowDown)]);
    }
    window.size = vec2(480.0, 320.0);
    let output = window.settle();
    let shown = seen(&window, &output);
    let marked = shown.iter().any(|text| text.starts_with("line 13"));
    assert!(marked, "{shown:?}");
}

#[test]
fn the_line_numbers_are_of_one_width() {
    let mut window = Window::new();
    let source = crate::timeline_support::open(&mut window, "a.log", &text_log(12));
    choose(&mut window, source, choice(BuiltinProfile::GenericText));
    window.size = vec2(1200.0, 1500.0);
    open_drawer(&mut window, "a.log");
    click(&mut window, "Open full preview");
    says(&mut window, "line  9");
    says(&mut window, "line 12");
}
