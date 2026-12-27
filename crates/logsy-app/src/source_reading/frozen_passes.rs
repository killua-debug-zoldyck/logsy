//! Reading frozen sources in passes, as the charts over all sources do: the
//! progress over every pass, the time of the events, and leaving out a
//! source that fails so that the others are read again without it.

use std::collections::BTreeSet;
use std::fmt::Display;

use logsy_analytics::{
    EventExtent, FrequencyOutcome, FrequencySourceReport, TimedSource, event_extent,
};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{SearchConfig, UntimedCounts};

use super::{FailedSource, Readable};
use crate::{Progress, SourceRead};

/// Tells a task's progress over all its passes.
pub(crate) struct Passes<'p, P: FnMut(Progress)> {
    /// The bytes of the passes that ended.
    done: u64,
    total: u64,
    progress: &'p mut P,
}

impl<'p, P: FnMut(Progress)> Passes<'p, P> {
    /// `passes` over `inputs`, none of them read yet.
    pub(crate) fn new(inputs: &[TimedSource<'_>], passes: u64, progress: &'p mut P) -> Self {
        Self {
            done: 0,
            total: total_len(inputs).saturating_mul(passes),
            progress,
        }
    }

    /// Tells that `read` bytes of the pass that runs were read.
    pub(crate) fn tell(&mut self, read: u64) {
        (self.progress)(Progress {
            completed: self.done.saturating_add(read).min(self.total),
            total: Some(self.total),
        });
    }

    /// The bytes read and to read so far.
    pub(crate) fn now(&self) -> Progress {
        Progress {
            completed: self.done.min(self.total),
            total: Some(self.total),
        }
    }

    /// The same, as a callback for one pass.
    pub(crate) fn reporter(&mut self) -> impl FnMut(u64) + '_ {
        |read| self.tell(read)
    }

    /// `inputs` are read once more than planned.
    pub(crate) fn again(&mut self, inputs: &[TimedSource<'_>]) {
        self.total = self.total.saturating_add(total_len(inputs));
    }

    /// A pass over `inputs` ended: they count as read.
    pub(crate) fn end_pass(&mut self, inputs: &[TimedSource<'_>]) {
        self.done = self.done.saturating_add(total_len(inputs));
    }
}

/// The length of a source as it is read now.
pub(crate) fn len(input: &TimedSource<'_>) -> u64 {
    input.source.reader.current_len().unwrap_or(0)
}

fn total_len(inputs: &[TimedSource<'_>]) -> u64 {
    inputs.iter().map(len).fold(0, u64::saturating_add)
}

/// The first and last time of the events of `inputs`, read again without
/// every source that fails, which is moved to `failed`, so that no source
/// that is not read widens the buckets, with the events of the sources read
/// that have no place on the timeline; `None` if it was cancelled, and
/// `None` inside if no event had a usable time. The pass is planned in
/// `passes`.
pub(crate) fn frozen_extent<P: FnMut(Progress)>(
    inputs: &mut Vec<TimedSource<'_>>,
    readable: &[Readable],
    search: &SearchConfig,
    failed: &mut Vec<FailedSource>,
    cancel: &CancellationToken,
    passes: &mut Passes<'_, P>,
) -> Option<(Option<EventExtent>, UntimedCounts)> {
    // Each round leaves out at least one source, or is the last.
    loop {
        let (extent, untimed, reports) = event_extent(inputs, search, cancel, passes.reporter());
        passes.end_pass(inputs);
        if is_cancelled(&reports) {
            return None;
        }
        if !take_failures(inputs, frequency_failures(&reports), readable, failed) {
            return Some((extent, untimed));
        }
        passes.again(inputs);
    }
}

/// The sources of `reports` that failed, with why.
pub(crate) fn frequency_failures(
    reports: &[FrequencySourceReport],
) -> impl Iterator<Item = (SourceId, String)> + '_ {
    reports.iter().filter_map(|report| {
        let error = report.result.as_ref().err()?;
        Some((report.source, error.to_string()))
    })
}

/// Whether a pass with `reports` was cancelled.
pub(crate) fn is_cancelled(reports: &[FrequencySourceReport]) -> bool {
    reports
        .iter()
        .any(|report| matches!(report.result, Ok(FrequencyOutcome::Cancelled)))
}

/// Moves the sources that failed from `inputs` to `failed`; whether any did.
pub(crate) fn take_failures(
    inputs: &mut Vec<TimedSource<'_>>,
    failures: impl IntoIterator<Item = (SourceId, String)>,
    readable: &[Readable],
    failed: &mut Vec<FailedSource>,
) -> bool {
    let before = failed.len();
    for (source, reason) in failures {
        failed.push(failure(readable, source, &reason));
    }
    let gone: BTreeSet<_> = failed[before..].iter().map(|one| one.source).collect();
    inputs.retain(|input| !gone.contains(&input.source.source));
    !gone.is_empty()
}

/// `inputs` as they were read.
pub(crate) fn read_of(inputs: &[TimedSource<'_>], readable: &[Readable]) -> Vec<SourceRead> {
    inputs
        .iter()
        .filter_map(|input| {
            let one = readable
                .iter()
                .find(|one| one.source == input.source.source)?;
            Some(SourceRead {
                source: one.source,
                label: one.label.clone(),
                generation: input.source.generation,
                len: len(input),
                reading: one.choice.clone(),
                lacks: one.lacks(),
            })
        })
        .collect()
}

/// `one` as a task reads it.
pub(crate) fn timed(one: &Readable) -> TimedSource<'_> {
    one.reading.timed_source(
        &one.file.reader,
        one.file.encoding,
        one.source,
        one.file.generation,
    )
}

fn label(readable: &[Readable], source: SourceId) -> String {
    let one = readable.iter().find(|one| one.source == source);
    one.map(|one| one.label.clone()).unwrap_or_default()
}

/// `source` failed for `reason`.
pub(crate) fn failure(
    readable: &[Readable],
    source: SourceId,
    reason: &dyn Display,
) -> FailedSource {
    FailedSource {
        source,
        label: label(readable, source),
        reason: reason.to_string(),
    }
}
