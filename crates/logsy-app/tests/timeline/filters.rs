//! The filters, and what each of them hides.

use logsy_app::{SearchInput, TabContent, TextChange, TimelineFilterChange, TimelineStage};
use logsy_parser::{Severity, SeverityFilter, TimeRange};
use logsy_workspace::SearchProfile;

use crate::support::{Bench, row, some, text_in_utc, text_line};

/// Two logs of three events; the second has a trace and no level on one line.
fn two_logs() -> Bench {
    let mut bench = Bench::new();
    let first = [(0, "INFO"), (10, "ERROR"), (20, "DEBUG")]
        .map(|(at, level)| text_line(at, level, "first"))
        .concat();
    bench.log("a.log", &first, text_in_utc());
    let second = format!(
        "{}{}  at needle.Here\n{}",
        text_line(5, "WARN", "second"),
        text_line(15, "ERROR", "second"),
        text_line(25, "?", "second")
    );
    bench.log("b.log", &second, text_in_utc());
    bench.build();
    bench
}

fn apply(bench: &mut Bench, change: TimelineFilterChange) {
    bench.bench().set_timeline_filter(change);
    bench.wait_for_end();
}

fn range(from: &str, to: &str) -> Option<TimeRange> {
    logsy_app::parse_time_range(from, to).ok().flatten()
}

fn needle(text: &str) -> TextChange {
    TextChange::Set(SearchInput {
        text: text.to_owned(),
        ..SearchInput::default()
    })
}

fn hidden(bench: &mut Bench) -> [u64; 4] {
    let counts = bench.timeline().counts();
    assert_eq!(counts.events, 6);
    let hidden = counts.hidden;
    let sum = hidden.source + hidden.time + hidden.severity + hidden.text;
    assert_eq!(counts.shown + sum, counts.events);
    [hidden.source, hidden.time, hidden.severity, hidden.text]
}

#[test]
fn the_source_filter_hides_and_counts() {
    let mut bench = two_logs();
    let b = bench.bench().session().sources()[1].id();
    let change = TimelineFilterChange {
        sources: Some([b].into()),
        ..TimelineFilterChange::default()
    };
    apply(&mut bench, change);
    let expected = [row("b.log", 1), row("b.log", 2), row("b.log", 4)];
    assert_eq!(bench.rows(), expected);
    assert_eq!(hidden(&mut bench), [3, 0, 0, 0]);
}

#[test]
fn the_time_filter_is_half_open_and_hides_untimed_events() {
    let mut bench = two_logs();
    let change = TimelineFilterChange {
        time: range("2026-03-01 09:15:05", "2026-03-01 09:15:15"),
        ..TimelineFilterChange::default()
    };
    apply(&mut bench, change);
    assert_eq!(bench.rows(), [row("b.log", 1), row("a.log", 2)]);
    assert_eq!(hidden(&mut bench), [0, 4, 0, 0]);
}

#[test]
fn the_severity_filter_hides_events_without_a_level_unless_asked_for() {
    let mut bench = two_logs();
    let change = |severity| TimelineFilterChange {
        severity: Some(severity),
        ..TimelineFilterChange::default()
    };
    apply(
        &mut bench,
        change(SeverityFilter::at_least(Severity::Warning)),
    );
    let loud = [row("b.log", 1), row("a.log", 2), row("b.log", 2)];
    assert_eq!(bench.rows(), loud);
    assert_eq!(hidden(&mut bench), [0, 0, 3, 0]);
    let unknown = SeverityFilter::at_least(Severity::Warning).and_unknown();
    apply(&mut bench, change(unknown));
    assert_eq!(bench.rows().last(), Some(&row("b.log", 4)));
    assert_eq!(hidden(&mut bench), [0, 0, 2, 0]);
}

#[test]
fn a_match_in_a_trace_line_shows_the_event_and_the_filter_is_kept_as_a_profile() {
    let mut bench = two_logs();
    let change = TimelineFilterChange {
        text: needle("needle"),
        ..TimelineFilterChange::default()
    };
    apply(&mut bench, change);
    assert_eq!(bench.rows(), [row("b.log", 2)]);
    assert_eq!(hidden(&mut bench), [0, 0, 0, 5]);
    let text = saved_text(&mut bench);
    let profile = SearchProfile::parse(&some(text.clone()), &Default::default());
    assert!(profile.is_ok_and(|profile| profile.query().is_match("a needle")));

    // Keeping leaves it, clearing removes it.
    apply(&mut bench, TimelineFilterChange::default());
    assert_eq!(saved_text(&mut bench), text);
    assert_eq!(bench.rows(), [row("b.log", 2)]);
    let clear = TimelineFilterChange {
        text: TextChange::Clear,
        ..TimelineFilterChange::default()
    };
    apply(&mut bench, clear);
    assert_eq!(saved_text(&mut bench), None);
    assert_eq!(bench.timeline().counts().shown, 6);
    apply(
        &mut bench,
        TimelineFilterChange {
            text: needle(""),
            ..TimelineFilterChange::default()
        },
    );
    assert_eq!(saved_text(&mut bench), None);
}

fn saved_text(bench: &mut Bench) -> Option<String> {
    let tab = bench.active().tab();
    match some(bench.bench().session().tab(tab)).content() {
        TabContent::Timeline(timeline) => timeline.text.clone(),
        TabContent::Source(_) | TabContent::Metrics(_) => {
            panic!("not the timeline")
        }
    }
}

#[test]
fn combined_filters_count_each_hidden_event_once() {
    let mut bench = two_logs();
    let a = bench.bench().session().sources()[0].id();
    let change = TimelineFilterChange {
        sources: Some([a].into()),
        time: range("2026-03-01 09:15:10", ""),
        severity: Some(SeverityFilter::at_least(Severity::Info)),
        text: needle("nothing has this"),
    };
    apply(&mut bench, change);
    assert!(bench.rows().is_empty());
    assert_eq!(hidden(&mut bench), [3, 1, 1, 1]);
}

#[test]
fn a_pattern_that_cannot_be_used_is_said() {
    let mut bench = two_logs();
    let change = TimelineFilterChange {
        text: TextChange::Set(SearchInput {
            text: "(".to_owned(),
            is_regex: true,
            ..SearchInput::default()
        }),
        ..TimelineFilterChange::default()
    };
    apply(&mut bench, change);
    let stage = bench.active().stage().clone();
    assert!(
        matches!(&stage, TimelineStage::Failed(why) if why.contains("regex")),
        "{stage:?}"
    );
    assert!(bench.active().timeline().is_none());
    assert_eq!(saved_text(&mut bench), None);
}
