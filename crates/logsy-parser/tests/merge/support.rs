//! Shared helpers: building timed events and running the merge.

use std::fmt::Display;
use std::time::Duration;

use logsy_model::{
    ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
};
use logsy_parser::{
    ChronologicalMerge, MergeConfig, MergedEvent, ReorderWindow, TimedEvent, UtcTimestamp,
};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// The `line`-th one-line event of `source` (line `line`, 10 bytes per line).
pub fn event(source: u64, line: u64) -> EventRef {
    let start = (line - 1) * 10;
    let span = must(
        ByteSpan::new(ByteOffset::new(start), ByteOffset::new(start + 9)),
        "span",
    );
    EventRef::new(
        Provenance::new(SourceId::from_raw(source), FileGeneration::FIRST, span),
        must(LineRange::new(line, 1), "lines"),
    )
}

/// `seconds` after the Unix epoch.
pub fn at(seconds: i64) -> UtcTimestamp {
    must(
        UtcTimestamp::from_unix(seconds, 0).ok_or("nanos"),
        "timestamp",
    )
}

/// One source's events, in file order, from optional timestamps in seconds.
pub fn source(id: u64, times: &[Option<i64>]) -> Vec<TimedEvent> {
    times
        .iter()
        .zip(1..)
        .map(|(time, line)| TimedEvent {
            event: event(id, line),
            timestamp: time.map(at),
        })
        .collect()
}

/// A configuration with a reorder window of `seconds` and a buffer of
/// `max_buffered` events.
pub fn config(seconds: u64, max_buffered: usize) -> MergeConfig {
    let window = must(ReorderWindow::new(Duration::from_secs(seconds)), "window");
    must(MergeConfig::new(window, max_buffered), "config")
}

/// Merges `sources`.
pub fn merge(sources: Vec<Vec<TimedEvent>>, config: MergeConfig) -> Vec<MergedEvent> {
    ChronologicalMerge::new(sources.into_iter().map(Vec::into_iter).collect(), config).collect()
}

/// Each merged event as (source, line, timestamp seconds, placement).
pub fn located(merged: &[MergedEvent]) -> Vec<(u64, u64, Option<i64>, logsy_parser::Placement)> {
    merged
        .iter()
        .map(|item| {
            (
                item.event.provenance().source().get(),
                item.event.lines().first(),
                item.timestamp.map(UtcTimestamp::unix_seconds),
                item.placement,
            )
        })
        .collect()
}
