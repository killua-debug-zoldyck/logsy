use std::error::Error;
use std::fmt;

use logsy_model::{ByteOffset, EventRef, FileGeneration};

use crate::{Placement, Severity, UtcTimestamp};

/// One event of a timeline: where it is and what a row shows besides its
/// text, which is read from the source when it is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineEntry {
    pub(crate) event: EventRef,
    /// The time it is ordered by: its own or, for an event without one, that
    /// of the event before it in its source.
    pub(crate) position: Option<UtcTimestamp>,
    /// The index of its source in the timeline's inputs.
    pub(crate) rank: u32,
    pub(crate) placement: Placement,
    pub(crate) severity: Option<Severity>,
    pub(crate) truncated: bool,
}

/// The size that the memory bound of `TimelineCap` is stated with.
const _: () = assert!(size_of::<TimelineEntry>() <= 80);

impl TimelineEntry {
    /// The original record: source, file generation, bytes and lines.
    pub fn event(&self) -> EventRef {
        self.event
    }

    /// The original record, if its source is still at the generation the
    /// timeline was built from.
    ///
    /// # Errors
    ///
    /// Returns [`StaleEntry`] if `current` is another generation: the bytes
    /// and lines then describe a file that is no longer there.
    pub fn event_in(&self, current: FileGeneration) -> Result<EventRef, StaleEntry> {
        let given = self.event.provenance().generation();
        if given == current {
            Ok(self.event)
        } else {
            Err(StaleEntry { given, current })
        }
    }

    /// When it happened; `None` if it has no usable time.
    pub fn timestamp(&self) -> Option<UtcTimestamp> {
        match self.placement {
            Placement::Untimed => None,
            Placement::InOrder | Placement::OutOfOrder => self.position,
        }
    }

    /// How it got its place.
    pub fn placement(&self) -> Placement {
        self.placement
    }

    /// Its level; `None` if it has none that Logsy knows.
    pub fn severity(&self) -> Option<Severity> {
        self.severity
    }

    /// Whether the event is longer than the read limit, so that the text
    /// filter saw only its beginning.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// The order of a timeline: time, then source, then place in the file.
    pub(crate) fn order(&self) -> (Option<UtcTimestamp>, u32, ByteOffset) {
        (self.position, self.rank, self.event.span().start())
    }
}

/// A timeline entry of a file generation that its source has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleEntry {
    /// The entry's generation.
    pub given: FileGeneration,
    /// The source's current generation.
    pub current: FileGeneration,
}

impl fmt::Display for StaleEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the timeline was built from file generation {} of this source, which is now on {}: \
             the file was rotated, truncated or replaced; build the timeline again",
            self.given.get(),
            self.current.get()
        )
    }
}

impl Error for StaleEntry {}
