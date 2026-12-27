//! The first event of a stretch of time in one source, for "Go to" from the
//! Events chart (UI redesign phase 7).

use std::fs::OpenOptions;
use std::io::Write;

use logsy_analytics::{FirstEvent, FrozenSources, SourceChange, first_event};
use logsy_model::CancellationToken;
use logsy_parser::SearchConfig;

use crate::support::{Log, inputs, must, profile, range};

fn first(basis: &FrozenSources, log: &Log, start: i64, end: i64) -> FirstEvent {
    let profile = profile();
    let logs = [log];
    let live = inputs(&logs, &profile);
    must(first_event(
        basis,
        &live[0],
        range(start, end),
        &SearchConfig::default(),
        &CancellationToken::new(),
    ))
}

fn line(found: &FirstEvent) -> u64 {
    match found {
        FirstEvent::Found(event) => event.lines().first(),
        other => panic!("{other:?}"),
    }
}

fn frozen(log: &Log) -> FrozenSources {
    let profile = profile();
    let logs = [log];
    FrozenSources::freeze(&inputs(&logs, &profile))
}

#[test]
fn the_first_event_in_file_order_whose_time_is_in_the_stretch_is_found() {
    let log = Log::new("1 INFO a\n5 WARN b\n  at trace\n7 ERROR c\n6 INFO d\n9 INFO e\n");
    let basis = frozen(&log);
    assert_eq!(line(&first(&basis, &log, 5, 8)), 2);
    // From 6 on: 7 comes before 6 in the file.
    assert_eq!(line(&first(&basis, &log, 6, 8)), 4);
    // The end is out.
    assert_eq!(line(&first(&basis, &log, 2, 6)), 2);
    assert_eq!(line(&first(&basis, &log, 9, 10)), 6);
}

#[test]
fn a_stretch_without_an_event_of_the_source_says_so() {
    let log = Log::new("1 INFO a\nno time here\n9 INFO e\n");
    let basis = frozen(&log);
    assert_eq!(first(&basis, &log, 2, 9), FirstEvent::None);
    assert_eq!(first(&basis, &log, 10, 20), FirstEvent::None);
}

#[test]
fn what_the_log_grew_by_is_not_looked_at_and_a_replaced_file_is_refused() {
    let log = Log::new("1 INFO a\n");
    let basis = frozen(&log);
    let mut file = must(OpenOptions::new().append(true).open(&log.path));
    must(file.write_all(b"5 INFO later\n"));
    assert_eq!(first(&basis, &log, 2, 9), FirstEvent::None);

    // Written again, shorter: `fs::write` empties it first.
    must(std::fs::write(&log.path, "9 X\n"));
    assert_eq!(
        first(&basis, &log, 0, 20),
        FirstEvent::Changed(SourceChange::Content)
    );
}

#[test]
fn a_cancelled_search_finds_nothing() {
    let log = Log::new("1 INFO a\n");
    let basis = frozen(&log);
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let found = must(first_event(
        &basis,
        &live[0],
        range(0, 20),
        &SearchConfig::default(),
        &cancel,
    ));
    assert_eq!(found, FirstEvent::Cancelled);
}
