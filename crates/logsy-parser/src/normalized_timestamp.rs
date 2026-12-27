use crate::UtcTimestamp;

/// How a local time was resolved around a daylight-saving change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DstResolution {
    /// The time maps to exactly one instant.
    Exact,
    /// The local time happened twice, when clocks went back. The
    /// normalized instant is the earlier one; `later` is the other.
    Ambiguous {
        /// The second occurrence.
        later: UtcTimestamp,
    },
    /// The local time never happened, when clocks went forward. The
    /// normalized instant reads it with the offset in force before the
    /// change, which places it after the gap on the new clock.
    Skipped,
}

/// A timestamp on the UTC timeline, with what had to be decided to put it
/// there, so the view can flag it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NormalizedTimestamp {
    pub(crate) instant: UtcTimestamp,
    pub(crate) dst: DstResolution,
    pub(crate) inferred_year: Option<i32>,
}

impl NormalizedTimestamp {
    /// The instant.
    pub fn instant(&self) -> UtcTimestamp {
        self.instant
    }

    /// How a daylight-saving change was resolved; [`DstResolution::Exact`]
    /// when none was involved.
    pub fn dst(&self) -> DstResolution {
        self.dst
    }

    /// The year that was inferred for a timestamp written without one.
    pub fn inferred_year(&self) -> Option<i32> {
        self.inferred_year
    }
}
