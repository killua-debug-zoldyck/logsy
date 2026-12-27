use logsy_model::EventRef;

use crate::UtcTimestamp;

/// One source's event as input to the merge: where it is and, if it has
/// one, its normalized time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimedEvent {
    /// The event.
    pub event: EventRef,
    /// Its time on the UTC timeline, or `None` if it has none (missing,
    /// invalid or not normalizable).
    pub timestamp: Option<UtcTimestamp>,
}

/// Where the merge put an event relative to its true time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placement {
    /// In time order (possibly after silent re-sorting within the window).
    InOrder,
    /// Out of order: more than the reorder window behind the latest
    /// event of its source, or emitted after a later event because the
    /// buffer was full. It keeps its true time and is never dropped.
    OutOfOrder,
    /// It has no time: it follows the previous event of its source (or
    /// comes first if none has a time yet).
    Untimed,
}

/// One event of the merged timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MergedEvent {
    /// The event.
    pub event: EventRef,
    /// Its true time, as given; `None` for untimed events.
    pub timestamp: Option<UtcTimestamp>,
    /// How it was placed.
    pub placement: Placement,
}

/// What [`ChronologicalMerge`](crate::ChronologicalMerge) can merge: one
/// event with its time, and whatever else travels with it.
pub trait Mergeable {
    /// The event once its place is known.
    type Merged;

    /// The event's time, if it has one.
    fn timestamp(&self) -> Option<UtcTimestamp>;

    /// The event at its place. `position` is the time it is ordered by: its
    /// own or, for an event without one, that of the event before it in its
    /// source (`None` before the first time).
    fn placed(self, placement: Placement, position: Option<UtcTimestamp>) -> Self::Merged;
}

impl Mergeable for TimedEvent {
    type Merged = MergedEvent;

    fn timestamp(&self) -> Option<UtcTimestamp> {
        self.timestamp
    }

    fn placed(self, placement: Placement, _: Option<UtcTimestamp>) -> MergedEvent {
        MergedEvent {
            event: self.event,
            timestamp: self.timestamp,
            placement,
        }
    }
}
