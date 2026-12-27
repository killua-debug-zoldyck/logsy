use std::collections::BTreeSet;

use logsy_model::CancellationToken;

use crate::timeline_source::{PlacedEvent, SourceEvents};
use crate::{
    ChronologicalMerge, MAX_TIMELINE_SOURCES, Placement, Timeline, TimelineConfig, TimelineCounts,
    TimelineEntry, TimelineError, TimelineFilter, TimelineInput,
};

/// Events between two progress reports.
const REPORT_INTERVAL: u64 = 1024;

/// How [`build_timeline`] ended.
#[derive(Debug)]
pub enum TimelineOutcome {
    /// The timeline, with the sources that failed among its reports.
    Built(Timeline),
    /// The token was cancelled; nothing is kept.
    Cancelled,
}

/// How far building a timeline has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineProgress {
    /// Bytes of all sources up to the events placed so far.
    pub read_bytes: u64,
    /// The length of all sources.
    pub total_bytes: u64,
}

/// Reads every event of `inputs` and builds the timeline of those that
/// `filter` shows.
///
/// Each source's events are grouped by its profile and timed by an
/// [`EventClock`](crate::EventClock), merged by [`ChronologicalMerge`], which
/// flags the ones far out of order, and placed at their true time. The order
/// of `inputs` decides between equal times. Hidden events are read and merged
/// too, so that what is out of order does not depend on the filter, and each
/// is counted under the filter that hides it.
///
/// # Memory
///
/// Text is read one event at a time and never kept. At any moment there are
/// at most: one line buffer and one event per source (at most
/// [`MAX_TIMELINE_SOURCES`], 1 MiB each by default), the events the merge
/// holds (`config.merge`), and twice `config.cap` entries of 80 bytes while
/// building, or once, with 4 bytes more each, when built. It does not depend on the size of the
/// sources. With more events than the cap, the earliest are kept and all are
/// counted.
///
/// Run it as a task, not on the UI thread. `cancel` is checked before every
/// read, and `on_progress` is called regularly and at the end.
///
/// # Errors
///
/// Returns [`TimelineError::TooManySources`] or
/// [`TimelineError::RepeatedSource`]. A source that fails to read is
/// reported in [`Timeline::reports`] and does not stop the others.
pub fn build_timeline(
    inputs: &[TimelineInput<'_>],
    filter: &TimelineFilter,
    config: &TimelineConfig,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(TimelineProgress),
) -> Result<TimelineOutcome, TimelineError> {
    check_sources(inputs)?;
    let sources: Vec<_> = (0_u32..)
        .zip(inputs)
        .map(|(rank, input)| SourceEvents::new(&input.source, rank, filter, &config.search, cancel))
        .collect();
    let total_bytes = sources.iter().map(SourceEvents::end).sum();
    let mut read_to = vec![0_u64; inputs.len()];
    let mut counts = TimelineCounts::default();
    let mut kept = EarliestEntries::new(config.cap.get());
    let mut merge = ChronologicalMerge::new(sources, config.merge);
    for placed in merge.by_ref() {
        let entry = placed.entry;
        count(&mut counts, &placed);
        if placed.hidden.is_none() {
            kept.push(entry);
        }
        if let Some(read) = read_to.get_mut(entry.rank as usize) {
            *read = (*read).max(entry.event.span().end().get());
        }
        if counts.events.is_multiple_of(REPORT_INTERVAL) {
            on_progress(TimelineProgress {
                read_bytes: read_to.iter().sum(),
                total_bytes,
            });
        }
    }
    // Every source stops at its next read once cancelled, which ends the loop.
    if cancel.is_cancelled() {
        return Ok(TimelineOutcome::Cancelled);
    }
    on_progress(TimelineProgress {
        read_bytes: total_bytes,
        total_bytes,
    });
    let sources = inputs
        .iter()
        .map(|input| (input.source.source.source, input.label.to_owned()))
        .collect();
    let reports = merge
        .into_sources()
        .into_iter()
        .map(SourceEvents::report)
        .collect();
    let entries = kept.finish();
    Ok(TimelineOutcome::Built(Timeline::new(
        entries, sources, counts, reports,
    )))
}

fn check_sources(inputs: &[TimelineInput<'_>]) -> Result<(), TimelineError> {
    if inputs.len() > MAX_TIMELINE_SOURCES {
        return Err(TimelineError::TooManySources {
            count: inputs.len(),
        });
    }
    let mut seen = BTreeSet::new();
    for input in inputs {
        let source = input.source.source.source;
        if !seen.insert(source) {
            return Err(TimelineError::RepeatedSource { source });
        }
    }
    Ok(())
}

fn count(counts: &mut TimelineCounts, placed: &PlacedEvent) {
    counts.events += 1;
    counts.out_of_order += u64::from(placed.entry.placement == Placement::OutOfOrder);
    counts.truncated += u64::from(placed.entry.truncated);
    if let Some(reason) = placed.untimed {
        counts.untimed.add(reason);
    }
    match placed.hidden {
        Some(filter) => counts.hidden.add(filter),
        None => counts.shown += 1,
    }
}

/// The first `cap` entries in timeline order, from entries that arrive nearly
/// in that order. It holds at most twice as many.
struct EarliestEntries {
    cap: usize,
    entries: Vec<TimelineEntry>,
}

impl EarliestEntries {
    fn new(cap: usize) -> Self {
        Self {
            cap,
            entries: Vec::new(),
        }
    }

    fn push(&mut self, entry: TimelineEntry) {
        self.entries.push(entry);
        if self.entries.len() >= self.cap.saturating_mul(2) {
            self.keep_earliest();
        }
    }

    fn keep_earliest(&mut self) {
        // Entries are nearly sorted, which this sort takes advantage of.
        self.entries.sort_by_key(TimelineEntry::order);
        self.entries.truncate(self.cap);
    }

    fn finish(mut self) -> Vec<TimelineEntry> {
        self.keep_earliest();
        self.entries.shrink_to_fit();
        self.entries
    }
}
