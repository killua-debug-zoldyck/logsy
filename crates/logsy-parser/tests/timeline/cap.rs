use logsy_parser::{
    DEFAULT_TIMELINE_CAP, MAX_TIMELINE_CAP, TimelineCap, TimelineConfig, TimelineFilter,
};

use crate::support::{Log, build_with, must, query, texts};

fn capped(max: usize) -> TimelineConfig {
    TimelineConfig {
        cap: must(TimelineCap::new(max)),
        ..TimelineConfig::default()
    }
}

#[test]
fn the_earliest_events_are_kept_and_all_are_counted() {
    let a = Log::new(1, "103 INFO a3\n101 INFO a1\n105 INFO a5\n");
    let b = Log::new(2, "102 INFO b2\n104 INFO b4\n");
    let logs = [&a, &b];
    let timeline = build_with(&logs, &TimelineFilter::default(), &capped(3));
    assert_eq!(
        texts(&logs, &timeline),
        ["101 INFO a1", "102 INFO b2", "103 INFO a3"]
    );
    assert_eq!(timeline.counts().shown, 5);
    let notice = must(timeline.notice().ok_or("no notice"));
    assert_eq!((notice.shown, notice.total), (3, 5));
    let message = notice.to_string();
    assert!(message.contains("3 of 5 events"), "{message}");
}

#[test]
fn a_timeline_within_the_cap_has_no_notice() {
    let log = Log::new(1, "100 INFO a\n101 INFO b\n");
    for cap in [2, 3] {
        let timeline = build_with(&[&log], &TimelineFilter::default(), &capped(cap));
        assert_eq!((timeline.len(), timeline.notice()), (2, None));
    }
}

#[test]
fn only_shown_events_use_up_the_cap() {
    let log = Log::new(
        1,
        "100 INFO x\n101 INFO y\n102 INFO x\n103 INFO y\n104 INFO y\n",
    );
    let filter = TimelineFilter {
        text: Some(query("y")),
        ..TimelineFilter::default()
    };
    let timeline = build_with(&[&log], &filter, &capped(2));
    assert_eq!(texts(&[&log], &timeline), ["101 INFO y", "103 INFO y"]);
    assert_eq!(timeline.notice().map(|notice| notice.total), Some(3));
}

#[test]
fn a_late_event_still_takes_its_place_under_the_cap() {
    // Every third event is far out of order, and there are many more than
    // the cap holds.
    let mut text = String::new();
    for n in 0..3_000 {
        let time = if n % 3 == 2 { 2_999 - n } else { 10_000 + n };
        text.push_str(&format!("{time} INFO x\n"));
    }
    let log = Log::new(1, &text);
    let timeline = build_with(&[&log], &TimelineFilter::default(), &capped(10));
    let seconds: Vec<_> = timeline
        .window(0..10)
        .iter()
        .filter_map(|entry| entry.timestamp())
        .map(|time| time.unix_seconds())
        .collect();
    assert_eq!(seconds, (0..10).map(|n| n * 3).collect::<Vec<_>>());
    assert_eq!(timeline.counts().shown, 3_000);
}

#[test]
fn the_cap_is_validated() {
    assert_eq!(TimelineCap::default().get(), DEFAULT_TIMELINE_CAP);
    assert!(TimelineCap::new(MAX_TIMELINE_CAP).is_ok());
    for bad in [0, MAX_TIMELINE_CAP + 1] {
        assert!(TimelineCap::new(bad).is_err());
    }
}
