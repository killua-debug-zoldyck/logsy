//! From a chart to its records and to the timeline, on screen.

use std::time::{Duration, Instant};

use eframe::egui::{Key, vec2};
use logsy_app::{RecordsStage, TabContent, TimelineStage};

use crate::frequency::{events_window, focus_plot};
use crate::log_window::{Window, key};
use crate::metrics::{field, metrics_window};
use crate::support::all_text;
use crate::timeline_room::walk_to;
use crate::timeline_support::{built, click, says};

const EVENTS: &str = "List these events";
const TIMELINE: &str = "Show this time in the timeline";

/// Waits until the records were looked for and nothing changes.
fn found(window: &mut Window) {
    let started = Instant::now();
    loop {
        let output = window.settle();
        let stage = window
            .main
            .workbench()
            .chart_records()
            .map(|one| one.stage().clone());
        if stage.is_some_and(|stage| stage != RecordsStage::Finding) {
            window.settle();
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "no records: {}",
            all_text(&output)
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The Events chart with its first bucket chosen.
fn first_bucket() -> Window {
    let mut window = events_window();
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    window
}

fn active_label(window: &Window) -> String {
    let session = window.main.workbench().session();
    let tab = session.active().and_then(|tab| session.tab(tab));
    match tab.map(|tab| tab.content()) {
        Some(TabContent::Source(one)) => session
            .source(one.source())
            .map_or_else(String::new, |source| source.label().to_owned()),
        _ => String::new(),
    }
}

#[test]
fn nothing_is_offered_before_a_bucket_is_chosen() {
    let mut window = events_window();
    let text = window.text();
    assert!(!text.contains(EVENTS) && !text.contains(TIMELINE), "{text}");
}

#[test]
fn a_bucket_lists_its_events_and_enter_goes_to_the_line() {
    let mut window = first_bucket();
    click(&mut window, EVENTS);
    found(&mut window);
    says(&mut window, "Chart records");
    says(
        &mut window,
        "5 records of Events from 2026-03-01 09:00:00 to 09:00:05 UTC.",
    );
    says(&mut window, "2026-03-01 09:00:02.000 WARN text 1");
    // The list has the keyboard: the third record is the last of a.log.
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::ArrowDown)]);
    window.act(vec![key(Key::ArrowDown)]);
    let records = window.main.workbench().chart_records();
    let third = records.and_then(|one| one.records().get(2).copied());
    let third = third.map(|record| record.span().start().get());
    window.act(vec![key(Key::Enter)]);
    assert_eq!(active_label(&window), "a.log");
    let view = window.main.workbench_mut().view();
    assert!(view.is_some_and(|view| {
        let line = view.selection().map(|selection| selection.start().get());
        !view.follow.is_following() && line.is_some() && line == third
    }));
}

#[test]
fn escape_closes_the_records() {
    let mut window = first_bucket();
    click(&mut window, EVENTS);
    found(&mut window);
    window.act(vec![key(Key::Escape)]);
    assert!(window.main.workbench().chart_records().is_none());
    let text = window.text();
    assert!(!text.contains("records of Events"), "{text}");
}

#[test]
fn a_stretch_becomes_the_time_filter_of_the_timeline() {
    let mut window = first_bucket();
    click(&mut window, TIMELINE);
    built(&mut window);
    let workbench = window.main.workbench();
    let session = workbench.session();
    let tab = session.active().and_then(|tab| session.tab(tab));
    let time = tab.and_then(|tab| match tab.content() {
        TabContent::Timeline(filter) => filter.time,
        _ => None,
    });
    let chart = workbench.frequency().and_then(|one| one.time_range(0..1));
    assert!(time.is_some() && time == chart, "{time:?} {chart:?}");
    let timeline = workbench.timeline().map(|one| one.stage().clone());
    assert_eq!(timeline, Some(TimelineStage::Built));
    let rows = workbench
        .timeline()
        .and_then(|one| one.timeline())
        .map(|one| one.len());
    assert_eq!(rows, Some(5));
}

#[test]
fn a_series_lists_the_records_of_its_values() {
    let mut window = metrics_window(vec![field("took")]);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    click(&mut window, "List the records of took");
    found(&mut window);
    says(
        &mut window,
        "1 record of took from 2026-03-01 09:00:00 to 09:00:00.500 UTC.",
    );
    says(&mut window, "took=0ms");
}

#[test]
fn in_a_window_with_room_for_the_strip_tab_reaches_both_actions_in_view() {
    let mut window = first_bucket();
    // In the smallest window the chart is only its header, so the actions
    // are not drawn; in this one they are.
    window.size = vec2(640.0, 480.0);
    window.settle();
    let visible = |name: &str| name == EVENTS || name == TIMELINE;
    walk_to(&mut window, key(Key::Tab), EVENTS, visible);
    walk_to(&mut window, key(Key::Tab), TIMELINE, visible);
    window.act(vec![key(Key::Enter)]);
    built(&mut window);
    // Two logs and the timeline.
    assert_eq!(window.main.workbench().session().tabs().len(), 3);
}

#[test]
fn a_timeline_that_cannot_be_opened_is_said() {
    let mut config = crate::timeline_support::quick();
    config.session.tabs = crate::support::must(logsy_app::TabLimit::new(2));
    let (mut window, ..) = crate::timeline_support::two_logs(config, 20);
    window.ctx.enable_accesskit();
    crate::frequency::show_events(&mut window);
    focus_plot(&mut window);
    window.send(vec![key(Key::Home)]);
    click(&mut window, TIMELINE);
    says(
        &mut window,
        "The timeline cannot be shown: at most 2 tabs can be open: close one to open another.",
    );
    assert!(window.main.workbench().timeline().is_none());
}
