use logsy_parser::Severity::{Error, Info, Warning};
use logsy_parser::{SeverityFilter, TimeRange, Timeline, TimelineFilter};

use logsy_search::{Matcher, RegexLimits, RegexPattern};

use crate::support::{Log, at, build, must, only, query, range, texts};

/// Two logs with every kind of event: levels, an unknown level, no time.
fn logs() -> (Log, Log) {
    (
        Log::new(
            1,
            "100 INFO a start\n101 WARN a slow\n102 ERROR a broke\nno time a\n103 LOUD a odd\n",
        ),
        Log::new(2, "100 INFO b start\n102 ERROR b slow\n200 INFO b end\n"),
    )
}

/// The texts shown, and the hidden counts (source, time, severity, text).
fn shown(filter: &TimelineFilter) -> (Vec<String>, [u64; 4]) {
    let (a, b) = logs();
    let timeline = build(&[&a, &b], filter);
    let counts = timeline.counts();
    let hidden = counts.hidden;
    let hidden = [hidden.source, hidden.time, hidden.severity, hidden.text];
    // Every event is either shown or hidden by one filter.
    assert_eq!(counts.events, 8);
    assert_eq!(counts.shown + hidden.iter().sum::<u64>(), counts.events);
    assert_eq!(counts.untimed.missing, 1, "counted whatever is hidden");
    (texts(&[&a, &b], &timeline), hidden)
}

#[test]
fn without_filters_everything_is_shown() {
    let (texts, hidden) = shown(&TimelineFilter::default());
    assert_eq!((texts.len(), hidden), (8, [0; 4]));
}

#[test]
fn a_source_filter_keeps_the_chosen_sources() {
    let filter = TimelineFilter {
        sources: only(&[2]),
        ..TimelineFilter::default()
    };
    let (texts, hidden) = shown(&filter);
    assert_eq!(
        texts,
        ["100 INFO b start", "102 ERROR b slow", "200 INFO b end"]
    );
    assert_eq!(hidden, [5, 0, 0, 0]);
}

#[test]
fn a_time_filter_includes_its_start_and_excludes_its_end() {
    let filter = TimelineFilter {
        time: Some(range(101, 103)),
        ..TimelineFilter::default()
    };
    let (texts, hidden) = shown(&filter);
    assert_eq!(
        texts,
        ["101 WARN a slow", "102 ERROR a broke", "102 ERROR b slow"]
    );
    // An event without a time is in no range.
    assert_eq!(hidden, [0, 5, 0, 0]);
}

#[test]
fn a_severity_filter_chooses_levels_and_whether_unknown_ones_count() {
    let with = |severity| TimelineFilter {
        severity: Some(severity),
        ..TimelineFilter::default()
    };
    let (texts, hidden) = shown(&with(SeverityFilter::at_least(Warning)));
    assert_eq!(
        texts,
        ["101 WARN a slow", "102 ERROR a broke", "102 ERROR b slow"]
    );
    assert_eq!(hidden, [0, 0, 5, 0]);

    let (texts, _) = shown(&with(SeverityFilter::at_least(Error).and_unknown()));
    assert_eq!(
        texts,
        [
            "102 ERROR a broke",
            "no time a",
            "102 ERROR b slow",
            "103 LOUD a odd"
        ]
    );

    let (texts, _) = shown(&with(SeverityFilter::of(&[Info])));
    assert_eq!(texts.len(), 3);
    assert_eq!(shown(&with(SeverityFilter::of(&[]))).1, [0, 0, 8, 0]);
}

#[test]
fn a_text_filter_is_a_search_query() {
    let filter = TimelineFilter {
        text: Some(query("slow")),
        ..TimelineFilter::default()
    };
    let (texts, hidden) = shown(&filter);
    assert_eq!(texts, ["101 WARN a slow", "102 ERROR b slow"]);
    assert_eq!(hidden, [0, 0, 0, 6]);
}

#[test]
fn a_text_filter_matches_any_line_of_an_event() {
    let log = Log::grouped(1, "100 ERROR boom\r\n  at slow.rs\r\n101 INFO next\r\n");
    let filter = TimelineFilter {
        text: Some(query("slow.rs")),
        ..TimelineFilter::default()
    };
    let timeline = build(&[&log], &filter);
    assert_eq!(timeline.len(), 1);
    assert_eq!(timeline.counts().hidden.text, 1);
    // The terminator is not part of a line.
    let end = RegexPattern {
        pattern: "boom$".to_owned(),
        ..RegexPattern::default()
    };
    let filter = TimelineFilter {
        text: Some(must(Matcher::regex(&end, &RegexLimits::default())).into()),
        ..TimelineFilter::default()
    };
    assert_eq!(build(&[&log], &filter).len(), 1);
}

#[test]
fn an_event_is_counted_under_the_first_filter_that_hides_it() {
    let filter = TimelineFilter {
        sources: only(&[1]),
        time: Some(range(100, 103)),
        severity: Some(SeverityFilter::at_least(Warning)),
        text: Some(query("slow")),
    };
    let (texts, hidden) = shown(&filter);
    assert_eq!(texts, ["101 WARN a slow"]);
    // All of b; "no time" and 103; INFO; "broke".
    assert_eq!(hidden, [3, 2, 1, 1]);
}

#[test]
fn a_hidden_event_still_decides_what_is_out_of_order() {
    let log = Log::new(1, "100 INFO a\n200 ERROR hidden\n101 INFO late\n");
    let filter = TimelineFilter {
        severity: Some(SeverityFilter::of(&[Info])),
        ..TimelineFilter::default()
    };
    let timeline: Timeline = build(&[&log], &filter);
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline.counts().out_of_order, 1);
}

#[test]
fn a_time_range_needs_a_start_before_its_end() {
    assert!(TimeRange::new(at(5), at(6)).is_ok());
    assert!(TimeRange::new(at(5), at(5)).is_err());
    assert!(TimeRange::new(at(6), at(5)).is_err());
    let range = range(5, 6);
    assert_eq!((range.start(), range.end()), (at(5), at(6)));
    assert!(range.contains(at(5)) && !range.contains(at(6)) && !range.contains(at(4)));
}
