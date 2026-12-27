//! A profile whose times need a time zone is not applied without one, and a
//! chart with nothing to draw says why (UI redesign phase 1).

use eframe::egui::{Event, Key, Modifiers};
use logsy_analytics::{MetricSourceSpec, MetricSpec};
use logsy_app::{FrequencyStage, MetricsStage, MetricsTab, ReadingChoice};
use logsy_parser::BuiltinProfile;

use crate::accessible::Tree;
use crate::frequency::{counted, show_events};
use crate::log_window::{Window, key_with};
use crate::metrics::read;
use crate::timeline_support::{built, choose, click, open, quick, says, timeline_rows};

/// `count` lines in the format of the log that gave no chart, with times in
/// local time: nothing in the line says their zone.
fn web_log(count: u32) -> Vec<u8> {
    lines(count, "")
}

/// `count` lines of that log, each time followed by `after_time`.
fn lines(count: u32, after_time: &str) -> Vec<u8> {
    (0..count)
        .map(|n| {
            format!(
                "2025-01-01 00:00:{:02}.000{after_time} [INFORMATION] WEB-04 w3wp[4004] \
                 TraceId=a7c3{n:04} Request starting PUT /api/v1/orders/{} time-taken-ms={}\n",
                n % 60,
                2_739_662 + n,
                2_000 + n
            )
        })
        .collect::<String>()
        .into_bytes()
}

const NO_ZONE: &str =
    "its times have no offset; enter a time zone such as UTC, Europe/Berlin or +05:30";

fn generic(zone: Option<&str>) -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: zone.map(str::to_owned),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

fn reading(window: &Window) -> ReadingChoice {
    let sources = window.main.workbench().session().sources();
    sources
        .first()
        .map(|source| source.reading().clone())
        .unwrap_or_default()
}

/// The name of the control that has the keyboard.
fn focused(window: &mut Window) -> String {
    Tree::of(&window.settle()).focus().1
}

#[test]
fn apply_is_refused_without_a_needed_zone_and_with_utc_the_events_are_placed() {
    let mut window = Window::new();
    window.ctx.enable_accesskit();
    open(&mut window, "web.log", &web_log(10));
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    crate::live::wait_for(&mut window, "Use all suggestions (0)");
    says(&mut window, "Needs a time zone");
    click(&mut window, "Use");
    // The keyboard is where the missing part goes.
    assert_eq!(focused(&mut window), "Time zone of web.log");
    says(&mut window, "Needs a time zone");
    click(&mut window, "Apply");
    says(&mut window, &format!("web.log: {NO_ZONE}."));
    assert_eq!(
        reading(&window),
        ReadingChoice::default(),
        "nothing applied"
    );
    // The click on Apply took the keyboard.
    click(&mut window, "Time zone");
    assert_eq!(focused(&mut window), "Time zone of web.log");
    window.act(vec![Event::Text("UTC".to_owned())]);
    click(&mut window, "Apply");
    let output = built(&mut window);
    assert_eq!(reading(&window), generic(Some("UTC")));
    let rows = timeline_rows(&output);
    assert!(!rows.is_empty());
    assert!(
        rows.iter().all(|row| !row.starts_with("no time")),
        "{rows:?}"
    );
}

#[test]
fn times_written_with_a_trailing_z_are_suggested_as_utc_and_applied_without_a_zone() {
    let mut window = Window::new();
    open(&mut window, "web.log", &lines(10, "Z"));
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    crate::live::wait_for(&mut window, "Use all suggestions (1)");
    click(&mut window, "Use");
    click(&mut window, "Apply");
    let output = built(&mut window);
    let mut utc = ReadingChoice::default();
    utc.set_builtin(Some(BuiltinProfile::GenericTextUtc));
    assert_eq!(reading(&window), utc);
    let rows = timeline_rows(&output);
    assert_eq!(rows.len(), 10, "{rows:?}");
    assert!(
        rows.iter().all(|row| !row.starts_with("no time")),
        "{rows:?}"
    );
}

#[test]
fn a_profile_chosen_from_the_list_is_checked_too() {
    let mut window = Window::new();
    open(&mut window, "web.log", &web_log(3));
    window.send(vec![key_with(Key::T, Modifiers::CTRL)]);
    crate::live::wait_for(&mut window, "Needs a time zone");
    click(&mut window, "Not read");
    click(&mut window, "Log4j");
    click(&mut window, "Apply");
    says(&mut window, &format!("web.log: {NO_ZONE}."));
    assert_eq!(reading(&window), ReadingChoice::default());
}

/// A window with the log read as a saved investigation from before the
/// check could hold it: Generic timestamped text without a zone.
fn without_a_zone() -> (Window, logsy_model::SourceId) {
    let mut window = Window::with_config(quick());
    let source = open(&mut window, "web.log", &web_log(10));
    choose(&mut window, source, generic(None));
    (window, source)
}

fn reasons(window: &mut Window) {
    says(
        window,
        "No event has a time that can be placed, so there is nothing to draw.",
    );
    says(
        window,
        "10 events have no time that can be placed: 0 without one, 0 malformed, 10 without \
         a zone or year.",
    );
    says(window, &format!("web.log: {NO_ZONE}."));
    says(window, "How sources are read");
}

#[test]
fn an_events_chart_with_nothing_to_draw_says_why_and_draws_once_a_zone_is_given() {
    let (mut window, source) = without_a_zone();
    show_events(&mut window);
    reasons(&mut window);
    choose(&mut window, source, generic(Some("UTC")));
    click(&mut window, "Count again");
    counted(&mut window);
    let frequency = window.main.workbench().frequency();
    assert_eq!(
        frequency.map(|one| one.stage()),
        Some(&FrequencyStage::Counted)
    );
    assert_eq!(frequency.map(|one| one.has_no_times()), Some(false));
    assert!(!window.text().contains("nothing to draw"));
    assert!(!window.text().contains(NO_ZONE));
}

#[test]
fn a_metrics_chart_with_nothing_to_draw_says_why_and_draws_once_a_zone_is_given() {
    let (mut window, source) = without_a_zone();
    window.send(vec![key_with(Key::L, Modifiers::CTRL)]);
    window.settle();
    window.main.workbench_mut().set_metrics_choice(MetricsTab {
        series: vec![MetricSpec {
            name: "took".to_owned(),
            source: MetricSourceSpec::Capture {
                pattern: r"time-taken-ms=(?<ms>\d+)".to_owned(),
                group: "ms".to_owned(),
            },
            value_type: Some("integer".to_owned()),
            unit: None,
        }],
        ..MetricsTab::default()
    });
    read(&mut window);
    reasons(&mut window);
    choose(&mut window, source, generic(Some("UTC")));
    click(&mut window, "Chart again");
    read(&mut window);
    let metrics = window.main.workbench().metrics();
    assert_eq!(metrics.map(|one| one.stage()), Some(&MetricsStage::Read));
    assert_eq!(metrics.map(|one| one.has_no_times()), Some(false));
    assert!(!window.text().contains("nothing to draw"));
    assert!(!window.text().contains(NO_ZONE));
}
