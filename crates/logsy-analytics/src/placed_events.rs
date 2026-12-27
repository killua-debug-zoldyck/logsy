use std::ops::ControlFlow;

use logsy_model::CancellationToken;
use logsy_parser::{
    EventClock, EventText, GroupingOutcome, SearchConfig, TimedSource, Untimed, UtcTimestamp,
    read_events,
};

use crate::{FrequencyOutcome, FrequencySourceReport};

/// Events between two progress reports.
const EVENTS_PER_PROGRESS: u64 = 1_024;

/// Reads every event of `inputs`, in file order per source, and hands each
/// to `visit` with its source and its instant on the UTC timeline, or why it
/// has none: the reading loop shared by [`count_events`](crate::count_events)
/// and [`event_extent`](crate::event_extent), so that both place the same
/// events at the same instants.
///
/// `on_progress` is told the bytes of `inputs` read so far, every 1,024
/// events and after each source; after the last it is the sum of the bytes
/// read, which is the sources' length unless one failed or was cancelled.
/// Every source is reported once; one that fails does not stop the others.
pub(crate) fn read_placed_events(
    inputs: &[TimedSource<'_>],
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(u64),
    mut visit: impl FnMut(&TimedSource<'_>, &EventText<'_>, Result<UtcTimestamp, Untimed>),
) -> Vec<FrequencySourceReport> {
    let mut done = 0u64;
    inputs
        .iter()
        .map(|input| {
            let mut clock = EventClock::new(input);
            let mut events = 0u64;
            let mut read_to = 0u64;
            let result = read_events(&input.source, config, cancel, |event| {
                events = events.saturating_add(1);
                read_to = event.event().provenance().span().end().get();
                let placed = clock.place(event).map(|timestamp| timestamp.instant());
                visit(input, event, placed);
                if events.is_multiple_of(EVENTS_PER_PROGRESS) {
                    on_progress(done.saturating_add(read_to));
                }
                ControlFlow::Continue(())
            });
            // An event's span leaves out the terminator of its last line, so a
            // source read to its end counts as read in full.
            if matches!(result, Ok(GroupingOutcome::Completed { .. })) {
                let len = input.source.reader.current_len().unwrap_or(read_to);
                read_to = read_to.max(len);
            }
            done = done.saturating_add(read_to);
            on_progress(done);
            FrequencySourceReport {
                source: input.source.source,
                result: result.map(|outcome| match outcome {
                    GroupingOutcome::Cancelled => FrequencyOutcome::Cancelled,
                    // `visit` never stops, so a stream that ends is complete.
                    GroupingOutcome::Completed { .. } | GroupingOutcome::Stopped => {
                        FrequencyOutcome::Counted { events }
                    }
                }),
            }
        })
        .collect()
}
