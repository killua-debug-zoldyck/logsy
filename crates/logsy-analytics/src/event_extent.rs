use logsy_model::CancellationToken;
use logsy_parser::{SearchConfig, TimedSource, UntimedCounts, UtcTimestamp};

use crate::FrequencySourceReport;
use crate::placed_events::read_placed_events;

/// The first and the last instant at which an event of some sources was
/// placed: what time buckets over all their events must cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventExtent {
    /// The earliest instant of an event.
    pub first: UtcTimestamp,
    /// The latest instant of an event; it can equal `first`.
    pub last: UtcTimestamp,
}

/// Finds the earliest and the latest instant of the events of `inputs`,
/// placed as [`count_events`](crate::count_events) places them, or `None`
/// if no event could be placed (no events, none with a usable time, or
/// cancelled before one was read), and the events that could not be placed,
/// by reason, so that a chart with nothing to draw can say why.
///
/// Every source is reported once, as by `count_events`, and `on_progress`
/// is told the bytes read in the same way. A source that fails adds the
/// events read before the failure. Memory is constant.
pub fn event_extent(
    inputs: &[TimedSource<'_>],
    config: &SearchConfig,
    cancel: &CancellationToken,
    on_progress: impl FnMut(u64),
) -> (
    Option<EventExtent>,
    UntimedCounts,
    Vec<FrequencySourceReport>,
) {
    let mut extent: Option<EventExtent> = None;
    let mut untimed = UntimedCounts::default();
    let reports = read_placed_events(inputs, config, cancel, on_progress, |_, _, placed| {
        let at = match placed {
            Ok(at) => at,
            Err(reason) => {
                untimed.add(reason);
                return;
            }
        };
        extent = Some(match extent {
            None => EventExtent {
                first: at,
                last: at,
            },
            Some(EventExtent { first, last }) => EventExtent {
                first: first.min(at),
                last: last.max(at),
            },
        });
    });
    let completed = reports
        .iter()
        .all(|report| !matches!(report.result, Ok(crate::FrequencyOutcome::Cancelled)));
    (extent.filter(|_| completed), untimed, reports)
}
