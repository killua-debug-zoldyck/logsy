use std::fs::OpenOptions;
use std::io::Write;

use logsy_analytics::{ChartPart, DrillDownOutcome, FrozenSources, SourceChange, count_events};
use logsy_io::{PositionedReader, ReadLimits};
use logsy_model::{CancellationToken, FileGeneration};
use logsy_parser::{SearchConfig, Severity};

use crate::support::{Log, buckets, drill, inputs, lines, must, profile, range, records};

fn errors() -> ChartPart<'static> {
    ChartPart::Events {
        time: range(0, 1_000),
        severity: Some(Some(Severity::Error)),
        query: None,
    }
}

fn append(log: &Log, text: &str) {
    let mut file = must(OpenOptions::new().append(true).open(&log.path));
    must(file.write_all(text.as_bytes()));
}

fn changed(outcome: &DrillDownOutcome) -> Vec<(u64, SourceChange)> {
    match outcome {
        DrillDownOutcome::SourcesChanged(changed) => changed
            .iter()
            .map(|(source, change)| (source.get(), *change))
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_log_that_grows_changes_neither_the_chart_nor_its_records() {
    // The last line is not finished when the chart is made.
    let log = Log::new("1 ERROR a\n2 ERROR b");
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    append(&log, "ut not this\n3 ERROR c\n");

    // The chart is drawn after the log has grown, from the frozen inputs.
    let (chart, _) = count_events(
        &basis.inputs(&live),
        buckets(0, 10, 10),
        &[],
        &SearchConfig::default(),
        &CancellationToken::new(),
        |_| {},
    );
    assert_eq!(chart.buckets()[0].total(), 2);
    append(&log, "4 ERROR d\n");

    let found = records(&basis, &live, &errors(), 2);
    assert_eq!(lines(&found), [(1, 1), (1, 2)]);
    assert_eq!(found.records[1].span().len(), 9, "as it was then");
}

#[test]
fn a_truncated_or_rewritten_source_is_reported_not_read() {
    for text in [
        "1 ERROR a\n",
        "9 ERROR z\n8 ERROR y\n7 ERROR x\n6 ERROR w\n",
    ] {
        let (a, b) = (
            Log::new("1 ERROR a\n2 ERROR b\n3 INFO c\n"),
            Log::new("1 ERROR a\n"),
        );
        let profile = profile();
        let logs = [&a, &b];
        let live = inputs(&logs, &profile);
        let basis = FrozenSources::freeze(&live);
        must(std::fs::write(&a.path, text));
        let outcome = drill(&basis, &live, &errors(), 3, 100);
        assert_eq!(changed(&outcome), [(1, SourceChange::Content)]);
    }
}

#[test]
fn a_source_at_another_generation_or_not_given_is_reported() {
    let log = Log::new("1 ERROR a\n");
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);

    let mut rotated = live.clone();
    rotated[0].source.generation = FileGeneration::from_raw(1);
    assert!(basis.inputs(&rotated).is_empty());
    let outcome = drill(&basis, &rotated, &errors(), 1, 100);
    assert_eq!(changed(&outcome), [(1, SourceChange::Generation)]);

    let outcome = drill(&basis, &[], &errors(), 1, 100);
    assert_eq!(changed(&outcome), [(1, SourceChange::Closed)]);
}

#[test]
fn a_replaced_file_does_not_hide_that_the_old_one_is_still_read() {
    // The open handle still reads the file the chart was made from.
    let log = Log::new("1 ERROR a\n");
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let moved = log.path.with_extension("old");
    must(std::fs::rename(&log.path, &moved));
    must(std::fs::write(&log.path, "5 ERROR new\n6 ERROR new\n"));
    records(&basis, &live, &errors(), 1);
    let _ = std::fs::remove_file(moved);
}

#[test]
fn a_number_that_does_not_fit_returns_no_records() {
    let log = Log::new("1 ERROR a\n2 ERROR b\n");
    let profile = profile();
    let logs = [&log];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    let outcome = drill(&basis, &live, &errors(), 3, 100);
    assert!(
        matches!(
            outcome,
            DrillDownOutcome::CountDiffers {
                expected: 3,
                found: 2
            }
        ),
        "{outcome:?}"
    );
}

#[test]
fn a_reader_with_the_smallest_read_limit_can_be_frozen() {
    let log = Log::new("1 ERROR a\n");
    let profile = profile();
    let tiny = must(PositionedReader::open(&log.path, must(ReadLimits::new(1))));
    let logs = [&log];
    let mut live = inputs(&logs, &profile);
    live[0].source.reader = &tiny;
    let basis = FrozenSources::freeze(&live);
    assert!(basis.failures().is_empty());
    assert_eq!(basis.inputs(&live).len(), 1);
    assert!(basis.changes(&live).is_empty());
}

#[test]
fn only_the_sources_of_the_chart_are_checked_and_read() {
    let (a, b) = (Log::new("1 ERROR a\n"), Log::new("2 ERROR b\n"));
    let profile = profile();
    let logs = [&a, &b];
    let live = inputs(&logs, &profile);
    let basis = FrozenSources::freeze(&live);
    // The chart left `b` out, say because reading it failed then.
    let chart = must(basis.only(|source| source == live[0].source.source));
    must(std::fs::write(&b.path, "9 ERROR z\n"));
    let found = records(&chart, &live[..1], &errors(), 1);
    assert_eq!(lines(&found), [(1, 1)]);
    // What is left out of the chart may change; what is in it may not.
    must(std::fs::write(&a.path, "9 ERROR z\n"));
    let outcome = drill(&chart, &live[..1], &errors(), 1, 100);
    assert_eq!(changed(&outcome), [(1, SourceChange::Content)]);
}

#[test]
fn a_change_reads_as_a_reason() {
    let texts = [
        SourceChange::Closed,
        SourceChange::Generation,
        SourceChange::Content,
        SourceChange::Unreadable,
    ]
    .map(|change| change.to_string());
    assert_eq!(
        texts,
        [
            "it was closed",
            "its file was rotated, truncated or replaced",
            "its content is different",
            "it cannot be read",
        ]
    );
}
