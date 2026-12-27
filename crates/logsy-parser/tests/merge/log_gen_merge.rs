//! Merging `log-gen` files with out-of-order records: fixtures with known
//! timestamps.

use std::ops::ControlFlow;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use log_gen::{GeneratorConfig, write_file};
use logsy_index::LineStream;
use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, decode, detect_source_encoding};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    ChronologicalMerge, MergeConfig, ParsedTimestamp, ParserProfile, Placement, ProfileLimits,
    ReorderWindow, TimedEvent, TimestampExtraction, UtcOffset, group_records,
};

use crate::support::must;

/// The records of a `log-gen` file as timed events, timestamps read with the
/// sample profile and placed in UTC (the generator writes UTC).
fn timed_events(path: &Path, source: u64, profile: &ParserProfile) -> Vec<TimedEvent> {
    let reader = must(PositionedReader::open(path, ReadLimits::default()), "open");
    let encoding = must(
        detect_source_encoding(&reader, EncodingChoice::Detect),
        "encoding",
    );
    let bytes = must(std::fs::read(path), "read");
    let mut stream = must(
        LineStream::new(&reader, encoding, 4096, 64 * 1024),
        "stream",
    );
    let rule = must(profile.timestamp().ok_or("missing"), "timestamp rule");
    let mut events = Vec::new();
    must(
        group_records(
            &mut stream,
            encoding.encoding,
            profile,
            SourceId::from_raw(source),
            FileGeneration::FIRST,
            &CancellationToken::new(),
            |record| {
                let span = record.event().span();
                let text = decode(
                    encoding.encoding,
                    &bytes[span.start().get() as usize..span.end().get() as usize],
                    span.start(),
                );
                let timestamp = match rule.extract(text.text()) {
                    TimestampExtraction::Parsed(ParsedTimestamp::Civil { datetime, .. }) => {
                        datetime.to_utc(UtcOffset::UTC)
                    }
                    other => panic!("unexpected timestamp {other:?}"),
                };
                events.push(TimedEvent {
                    event: record.event(),
                    timestamp,
                });
                ControlFlow::Continue(())
            },
        ),
        "group",
    );
    events
}

fn fixtures() -> Vec<Vec<TimedEvent>> {
    let profile = {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profiles/log-gen-text.toml");
        let text = must(std::fs::read_to_string(path), "read profile");
        must(
            ParserProfile::parse(&text, &ProfileLimits::default()),
            "profile",
        )
    };
    (1..=3)
        .map(|seed| {
            let config = GeneratorConfig {
                seed,
                target_bytes: 32 * 1024,
                interval_ms: 100,
                out_of_order_per_mille: 100,
                out_of_order_max_ms: 2_000,
                malformed_per_mille: 0,
                ..GeneratorConfig::default()
            };
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "logsy-parser-merge-{}-{seed}-{unique}.log",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&path);
            must(write_file(&config, &path), "generate");
            let events = timed_events(&path, seed, &profile);
            let _ = std::fs::remove_file(&path);
            events
        })
        .collect()
}

fn merge_with(sources: &[Vec<TimedEvent>], window: Duration) -> Vec<logsy_parser::MergedEvent> {
    let config = must(
        MergeConfig::new(must(ReorderWindow::new(window), "window"), 100_000),
        "config",
    );
    ChronologicalMerge::new(
        sources
            .iter()
            .map(|events| events.clone().into_iter())
            .collect(),
        config,
    )
    .collect()
}

/// Whether each event, in file order, is later than `window` behind the
/// latest timestamp before it in its source.
fn late_by_window(events: &[TimedEvent], window: Duration) -> Vec<bool> {
    let mut latest = None;
    events
        .iter()
        .map(|event| {
            let time = must(event.timestamp.ok_or("untimed"), "timed event");
            let late = latest
                .is_some_and(|max: logsy_parser::UtcTimestamp| time < max.saturating_sub(window));
            latest = latest.max(Some(time));
            late
        })
        .collect()
}

#[test]
fn a_window_wider_than_the_disorder_yields_one_sorted_timeline() {
    let sources = fixtures();
    let total: usize = sources.iter().map(Vec::len).sum();

    let merged = merge_with(&sources, Duration::from_secs(5));

    assert_eq!(merged.len(), total);
    assert!(
        merged
            .iter()
            .all(|item| item.placement == Placement::InOrder)
    );
    let mut expected: Vec<_> = sources
        .iter()
        .enumerate()
        .flat_map(|(rank, events)| {
            events
                .iter()
                .enumerate()
                .map(move |(seq, event)| (event.timestamp, rank, seq, event.event))
        })
        .collect();
    expected.sort_by_key(|(time, rank, seq, _)| (*time, *rank, *seq));
    let order: Vec<_> = merged.iter().map(|item| item.event).collect();
    let expected: Vec<_> = expected.into_iter().map(|(.., event)| event).collect();
    assert_eq!(order, expected);
}

#[test]
fn a_narrow_window_flags_exactly_the_late_records_and_drops_none() {
    let sources = fixtures();
    let window = Duration::from_millis(500);
    let total: usize = sources.iter().map(Vec::len).sum();

    let merged = merge_with(&sources, window);

    assert_eq!(merged.len(), total);
    let mut expected_late: Vec<_> = sources
        .iter()
        .flat_map(|events| {
            events
                .iter()
                .zip(late_by_window(events, window))
                .filter(|(_, late)| *late)
                .map(|(event, _)| event.event)
        })
        .collect();
    let mut flagged: Vec<_> = merged
        .iter()
        .filter(|item| item.placement == Placement::OutOfOrder)
        .map(|item| item.event)
        .collect();
    expected_late.sort();
    flagged.sort();
    assert!(!expected_late.is_empty(), "fixtures have late records");
    assert_eq!(flagged, expected_late);
    let in_order: Vec<_> = merged
        .iter()
        .filter(|item| item.placement == Placement::InOrder)
        .map(|item| item.timestamp)
        .collect();
    assert!(in_order.windows(2).all(|pair| pair[0] <= pair[1]));
    for item in &merged {
        let original = sources
            .iter()
            .flatten()
            .find(|event| event.event == item.event)
            .expect("merged event comes from a source");
        assert_eq!(item.timestamp, original.timestamp, "true time kept");
    }
}
