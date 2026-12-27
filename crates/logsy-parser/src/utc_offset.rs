/// Largest offset accepted, in seconds: ±23:59, the range ISO 8601 allows.
const MAX_OFFSET_SECONDS: i32 = 23 * 3600 + 59 * 60;

/// A fixed offset from UTC, such as `+01:00`, as written in a timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcOffset {
    seconds: i32,
}

impl UtcOffset {
    /// UTC itself, written `Z` or `+00:00`.
    pub const UTC: Self = Self { seconds: 0 };

    /// The offset of `seconds` east of UTC, or `None` beyond ±23:59.
    pub const fn from_seconds(seconds: i32) -> Option<Self> {
        if seconds >= -MAX_OFFSET_SECONDS && seconds <= MAX_OFFSET_SECONDS {
            Some(Self { seconds })
        } else {
            None
        }
    }

    /// Seconds east of UTC; negative west of it.
    pub const fn seconds(self) -> i32 {
        self.seconds
    }
}
