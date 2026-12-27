use std::time::Instant;

use logsy_parser::{
    ChronologicalMerge, DEFAULT_MAX_BUFFERED_EVENTS, MergeConfig, Placement, ReorderWindow,
    TimedEvent,
};

use crate::spread_sequence::spread;
use crate::synthetic_events::{at_millis, event};
use crate::{BenchError, Report, RunPlan};

/// Events are moved back by less than this, well within the default reorder
/// window, so every one of them is in order once re-sorted.
const JITTER_MS: u64 = 1_000;

/// Merging synthetic events of several sources into one timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeWorkload {
    /// Events in all, one per millisecond, dealt to the sources in turn.
    pub events: u64,
    /// Sources.
    pub sources: u32,
    /// Most events the merge may hold.
    pub buffer: usize,
}

impl Default for MergeWorkload {
    fn default() -> Self {
        Self {
            events: 1_000_000,
            sources: 4,
            buffer: DEFAULT_MAX_BUFFERED_EVENTS,
        }
    }
}

/// Measures `merge_ns_per_event`, once per run, with the default reorder
/// window. `out_of_order` counts the events the merge had to flag, which a
/// buffer too small for the window causes.
///
/// # Errors
///
/// Returns a [`BenchError`] if there are no events or sources, or the buffer
/// is invalid.
pub fn run_merge(workload: MergeWorkload, plan: &RunPlan) -> Result<Report, BenchError> {
    if workload.events == 0 || workload.sources == 0 {
        return Err(BenchError::invalid(
            "a merge needs at least one event and one source",
        ));
    }
    let config = MergeConfig::new(ReorderWindow::default(), workload.buffer)?;
    let mut nanos = Vec::new();
    let (mut merged, mut out_of_order) = (0_u64, 0_u64);
    for _ in 0..plan.runs() {
        let sources = (0..workload.sources)
            .map(|source| source_events(workload, source))
            .collect::<Result<Vec<_>, _>>()?;
        let sources = sources.into_iter().map(Vec::into_iter).collect();
        (merged, out_of_order) = (0, 0);
        let started = Instant::now();
        for placed in ChronologicalMerge::new(sources, config) {
            merged += 1;
            out_of_order += u64::from(placed.placement == Placement::OutOfOrder);
        }
        nanos.push(started.elapsed().as_nanos() as f64 / workload.events as f64);
    }
    let mut report = Report::new("merge");
    report.add_fact("runs", plan.runs());
    report.add_fact("events", workload.events);
    report.add_fact("sources", workload.sources);
    report.add_fact("buffer", workload.buffer);
    report.add_fact("merged", merged);
    report.add_fact("out_of_order", out_of_order);
    report.add_metric("merge_ns_per_event", nanos)?;
    Ok(report)
}

fn source_events(workload: MergeWorkload, source: u32) -> Result<Vec<TimedEvent>, BenchError> {
    (u64::from(source)..workload.events)
        .step_by(workload.sources as usize)
        .enumerate()
        .map(|(position, index)| {
            Ok(TimedEvent {
                event: event(source, position as u64)?,
                timestamp: Some(at_millis(JITTER_MS + index - spread(index, JITTER_MS))?),
            })
        })
        .collect()
}
