use std::time::Duration;

use logsy_model::SourceId;

/// The event of one source that is nearest to a chosen time, from
/// [`Timeline::nearest`](crate::Timeline::nearest).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NearestInSource {
    /// The source.
    pub source: SourceId,
    /// Its nearest event, or why there is none.
    pub nearest: Nearest,
}

/// What is nearest to a chosen time in one source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nearest {
    /// An event.
    Event {
        /// Its place in the timeline; `Timeline::entry` gives the entry.
        index: usize,
        /// The time between it and the chosen one.
        distance: Duration,
        /// Whether a nearer event may be among those that the timeline's cap
        /// cut off. The view must then say that the answer is not certain.
        beyond_cap: bool,
    },
    /// The source has no event with a time, as far as the filters show.
    NoTimedEvents,
    /// The timeline holds no event of this source with a time, but it was cut
    /// at its cap, so there may be one.
    Unknown,
}
