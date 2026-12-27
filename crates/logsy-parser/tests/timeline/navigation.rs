use logsy_model::FileGeneration;
use logsy_parser::TimelineFilter;

use crate::support::{Log, at, build, must, texts};

#[test]
fn a_window_is_any_part_of_the_list() {
    let log = Log::new(
        1,
        &(0..100)
            .map(|n| format!("{n} INFO x\n"))
            .collect::<String>(),
    );
    let timeline = build(&[&log], &TimelineFilter::default());
    let seconds = |from, to| {
        let window = timeline.window(from..to);
        window
            .iter()
            .filter_map(|entry| entry.timestamp())
            .map(|time| time.unix_seconds())
            .collect::<Vec<_>>()
    };
    assert_eq!(seconds(10, 13), [10, 11, 12]);
    // Beyond the end, and backwards: what there is, without a panic.
    assert_eq!(seconds(98, 200), [98, 99]);
    assert_eq!(seconds(200, 300), []);
    let (late, early) = (7, 3);
    assert_eq!(seconds(late, early), []);
}

#[test]
fn a_time_leads_to_the_first_entry_at_or_after_it() {
    let log = Log::new(
        1,
        "head\n100 INFO a\n100 INFO b\nstray\n105 INFO c\n200 INFO d\n102 INFO late\n",
    );
    let timeline = build(&[&log], &TimelineFilter::default());
    assert_eq!(
        texts(&[&log], &timeline),
        [
            "head",
            "100 INFO a",
            "100 INFO b",
            "stray",
            "102 INFO late",
            "105 INFO c",
            "200 INFO d"
        ]
    );
    for (seconds, position) in [
        (0, 1),
        (100, 1),
        (101, 4),
        (102, 4),
        (103, 5),
        (200, 6),
        (201, 7),
    ] {
        assert_eq!(
            timeline.first_at_or_after(at(seconds)),
            position,
            "{seconds}"
        );
    }
}

#[test]
fn an_entry_leads_back_to_its_bytes_and_lines() {
    let text = "100 ERROR é boom\r\n  at one\r\n101 INFO next\r\n";
    let log = Log::grouped(1, text);
    let timeline = build(&[&log], &TimelineFilter::default());
    let entry = must(timeline.entry(1).ok_or("no entry"));
    let event = must(entry.event_in(FileGeneration::FIRST));
    assert_eq!(event.lines().first(), 3);
    let start = text.find("101").map(|at| at as u64);
    assert_eq!(Some(event.span().start().get()), start);
    assert_eq!(log.text(entry), "101 INFO next");
}

#[test]
fn an_entry_of_an_older_generation_is_stale() {
    let log = Log::new(1, "100 INFO a\n");
    let timeline = build(&[&log], &TimelineFilter::default());
    let entry = must(timeline.entry(0).ok_or("no entry"));
    let now = FileGeneration::from_raw(1);
    let stale = entry.event_in(now).expect_err("stale");
    assert_eq!((stale.given, stale.current), (FileGeneration::FIRST, now));
    assert!(stale.to_string().contains("rotated"), "{stale}");
}
