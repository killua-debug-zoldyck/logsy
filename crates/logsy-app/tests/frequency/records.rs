//! From a bucket or stretch of the Events chart to exactly the records it
//! counts, and from a stretch to the time filter of the timeline.

use std::fs;

use logsy_app::{
    ChartRecords, Freshness, JumpNotice, RecordsStage, TabContent, TimelineStage, Workbench,
};
use logsy_model::SourceId;
use logsy_parser::TimeRange;

use crate::support::{Bench, forty_minutes_for, json, must, some, text_in_utc, text_line};

/// Lines at 0 s and 9 s, both in the first bucket of 10 s, then 10 s, the
/// first instant of the second, and 25 s in the third.
fn edges() -> String {
    [(0, "a"), (9, "b"), (10, "c"), (25, "d")]
        .map(|(second, message)| text_line(second, "INFO", message))
        .concat()
}

/// A counted chart of one log with [`edges`].
pub fn counted() -> (Bench, SourceId) {
    let mut bench = Bench::new();
    let source = bench.log("a.log", &edges(), text_in_utc());
    bench.count_with(forty_minutes_for(None));
    (bench, source)
}

fn wait_for_records(bench: &mut Bench) -> &ChartRecords {
    bench.wait("the records", |bench| {
        bench
            .chart_records()
            .is_some_and(|records| records.stage() != &RecordsStage::Finding)
    });
    some(bench.bench().chart_records())
}

/// The byte where each record starts.
fn starts(records: &ChartRecords) -> Vec<u64> {
    let records = records.records().iter();
    records.map(|record| record.span().start().get()).collect()
}

/// Where each line of [`edges`] starts.
pub fn line_starts() -> Vec<u64> {
    let len = text_line(0, "INFO", "a").len() as u64;
    (0..4).map(|line| line * len).collect()
}

#[test]
fn a_bucket_lists_exactly_the_events_it_counts_edges_included() {
    let (mut bench, _) = counted();
    let counted = some(bench.counted().values(0..1)).total;
    assert_eq!(counted, 2);
    bench.bench().list_event_records(0..1);
    let records = wait_for_records(&mut bench);
    assert_eq!(records.stage(), &RecordsStage::Found);
    assert_eq!(records.total(), counted);
    assert_eq!(starts(records), line_starts()[..2]);
    assert_eq!(records.notice(), None);
    let first = some(bench.counted().time_range(0..1));
    assert_eq!(some(bench.bench().chart_records()).time(), first);

    // A stretch sums its buckets.
    bench.bench().list_event_records(0..3);
    let records = wait_for_records(&mut bench);
    assert_eq!(records.total(), 4);
    assert_eq!(starts(records), line_starts());
}

#[test]
fn the_records_show_their_first_lines() {
    let (mut bench, _) = counted();
    bench.bench().list_event_records(1..2);
    wait_for_records(&mut bench);
    bench.wait("the text", |bench| {
        bench.read_chart_records(0..1);
        bench
            .chart_records()
            .and_then(|records| records.text(0))
            .is_some()
    });
    let records = some(bench.bench().chart_records());
    let text = must(some(records.text(0)).clone());
    assert_eq!(text.text, text_line(10, "INFO", "c").trim_end());
}

#[test]
fn a_record_leads_to_its_line_in_its_source() {
    let (mut bench, source) = counted();
    // From another tab.
    must(bench.bench().open_timeline());
    let timeline = bench.bench().session().active();
    bench.bench().list_event_records(0..3);
    wait_for_records(&mut bench);
    bench.bench().go_to_chart_record(2);
    let wanted = line_starts()[2];
    bench.wait("the line", |bench| {
        bench.view().is_some_and(|view| {
            let at = view.selection().map(|selection| selection.start().get());
            view.source.id() == source && at == Some(wanted)
        })
    });
    assert_ne!(bench.bench().session().active(), timeline);
    assert_eq!(bench.bench().take_jump_notice(), None);
}

#[test]
fn a_source_that_only_grew_gives_the_same_records() {
    let (mut bench, source) = counted();
    bench.append("a.log", &text_line(5, "INFO", "later"));
    bench.wait("the growth", |bench| {
        some(bench.frequency()).freshness(source) == Freshness::Grown
    });
    bench.bench().list_event_records(0..1);
    let records = wait_for_records(&mut bench);
    assert_eq!(records.stage(), &RecordsStage::Found);
    assert_eq!(starts(records), line_starts()[..2]);
}

#[test]
fn the_records_are_found_with_the_profile_of_the_chart() {
    let (mut bench, source) = counted();
    // With this profile no line has a time, so no record would be found.
    must(bench.bench().set_reading(source, json()));
    bench.bench().list_event_records(0..1);
    let records = wait_for_records(&mut bench);
    assert_eq!(records.stage(), &RecordsStage::Found);
    assert_eq!(starts(records), line_starts()[..2]);
}

pub fn replace(bench: &mut Bench, source: SourceId) {
    let path = bench.folder.join("a.log");
    must(fs::rename(&path, path.with_extension("old")));
    bench.write("a.log", &text_line(1, "INFO", "new"));
    bench.wait("the replacement", |bench| {
        some(bench.frequency()).freshness(source) == Freshness::Replaced
    });
}

#[test]
fn a_replaced_source_is_reported_and_no_record_is_listed() {
    let (mut bench, source) = counted();
    replace(&mut bench, source);
    bench.bench().list_event_records(0..1);
    let records = wait_for_records(&mut bench);
    let RecordsStage::Changed(changed) = records.stage() else {
        panic!("{:?}", records.stage());
    };
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].source, source);
    assert_eq!(changed[0].label, "a.log");
    assert_eq!(
        changed[0].reason,
        "its file was rotated, truncated or replaced"
    );
    assert!(records.records().is_empty());
}

#[test]
fn nothing_jumps_into_a_source_replaced_after_its_records_were_listed() {
    let (mut bench, source) = counted();
    let chart = some(bench.bench().session().active());
    bench.bench().list_event_records(0..1);
    wait_for_records(&mut bench);
    replace(&mut bench, source);
    bench.wait("the records see it", |bench| {
        some(bench.chart_records()).freshness(source) == Freshness::Replaced
    });
    bench.bench().go_to_chart_record(0);
    bench.frame();
    assert_eq!(bench.bench().session().active(), Some(chart));
    let notice = some(bench.bench().take_jump_notice());
    assert!(matches!(notice, JumpNotice::ChartStale), "{notice:?}");
    assert_eq!(
        notice.to_string(),
        "the file of this record was rotated, truncated or replaced since the chart \
         was made; make the chart again"
    );
}

#[test]
fn the_newer_request_wins_and_a_cancelled_one_stays_cancelled() {
    let (mut bench, _) = counted();
    bench.bench().list_event_records(0..1);
    bench.bench().list_event_records(0..3);
    let records = wait_for_records(&mut bench);
    assert_eq!(records.total(), 4);
    bench.frames_for_a_while();
    assert_eq!(some(bench.bench().chart_records()).total(), 4);

    bench.bench().list_event_records(0..1);
    bench.bench().cancel_chart_records();
    bench.frames_for_a_while();
    let records = some(bench.bench().chart_records());
    assert_eq!(records.stage(), &RecordsStage::Cancelled);
    assert!(records.records().is_empty());

    bench.bench().close_chart_records();
    assert!(bench.bench().chart_records().is_none());
}

#[test]
fn nothing_is_listed_without_a_chart_or_outside_it() {
    let mut bench = Bench::new();
    bench.log("a.log", &edges(), text_in_utc());
    bench.bench().list_event_records(0..1);
    assert!(bench.bench().chart_records().is_none());
    bench.count_with(forty_minutes_for(None));
    bench.bench().list_event_records(240..241);
    bench.bench().list_event_records(3..3);
    assert!(bench.bench().chart_records().is_none());
}

fn timeline_time(workbench: &Workbench) -> Option<TimeRange> {
    let session = workbench.session();
    let tab = session.tab(session.active()?)?;
    match tab.content() {
        TabContent::Timeline(filter) => filter.time,
        _ => None,
    }
}

#[test]
fn a_stretch_becomes_the_time_filter_of_the_timeline() {
    let (mut bench, _) = counted();
    let stretch = some(bench.counted().time_range(1..3));
    must(bench.bench().filter_timeline_by_time(stretch));
    assert_eq!(timeline_time(bench.bench()), Some(stretch));
    bench.wait("the timeline", |bench| {
        bench
            .timeline()
            .is_some_and(|timeline| timeline.stage() == &TimelineStage::Built)
    });
    let timeline = some(some(bench.bench().timeline()).timeline());
    assert_eq!(timeline.len(), 2, "the events at 10 s and 25 s");

    // Again from the chart: the same timeline tab takes the new time.
    let charts = bench.bench().session().tabs().len();
    let first = some(bench.counted().time_range(0..1));
    must(bench.bench().filter_timeline_by_time(first));
    assert_eq!(bench.bench().session().tabs().len(), charts);
    assert_eq!(timeline_time(bench.bench()), Some(first));
}
