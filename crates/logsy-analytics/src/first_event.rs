//! The first event of one source in a stretch of time: where "Go to" takes
//! the log from a chosen stretch of the Events chart.

use std::ops::ControlFlow;

use logsy_model::{CancellationToken, EventRef};
use logsy_parser::{
    EventClock, FrozenSources, GroupingOutcome, SearchConfig, SourceChange, TimeRange, TimedSource,
    read_events,
};

use crate::DrillDownError;

/// What [`first_event`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstEvent {
    /// The first event in file order whose time is in the stretch.
    Found(EventRef),
    /// No event of the source has its time in the stretch.
    None,
    /// The source changed since the chart was made, so its events of then
    /// cannot be told any more.
    Changed(SourceChange),
    /// The token was cancelled.
    Cancelled,
}

/// Finds the first event of `input`, in file order, whose time is in `time`,
/// reading the source as `frozen` holds it: the bytes it grew by since are
/// not looked at, so the event is one that the chart counted. Times are
/// placed as the chart placed them.
///
/// It reads the source up to the event, or to its end if there is none, and
/// `cancel` is checked as it reads: run it as a task.
///
/// # Errors
///
/// Returns a [`DrillDownError`] if the source cannot be read.
pub fn first_event(
    frozen: &FrozenSources,
    input: &TimedSource<'_>,
    time: TimeRange,
    config: &SearchConfig,
    cancel: &CancellationToken,
) -> Result<FirstEvent, DrillDownError> {
    let source = input.source.source;
    let inputs = std::slice::from_ref(input);
    let change = |frozen: &FrozenSources| {
        let changes = frozen.changes(inputs);
        let mine = changes.into_iter().find(|(changed, _)| *changed == source);
        mine.map(|(_, change)| change)
    };
    if let Some(change) = change(frozen) {
        return Ok(FirstEvent::Changed(change));
    }
    // Not frozen with the chart: nothing of it was counted.
    let Some(input) = frozen.inputs(inputs).pop() else {
        return Ok(FirstEvent::Changed(SourceChange::Closed));
    };
    let mut clock = EventClock::new(&input);
    let mut found = None;
    let outcome = read_events(&input.source, config, cancel, |event| {
        let placed = clock.place(event);
        if placed.is_ok_and(|placed| time.contains(placed.instant())) {
            found = Some(event.event());
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    });
    match outcome {
        Ok(GroupingOutcome::Cancelled) => Ok(FirstEvent::Cancelled),
        Ok(GroupingOutcome::Completed { .. } | GroupingOutcome::Stopped) => {
            Ok(found.map_or(FirstEvent::None, FirstEvent::Found))
        }
        Err(error) => Err(DrillDownError::Read { source, error }),
    }
}
