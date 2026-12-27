use crate::{CivilDateTime, UtcOffset, UtcTimestamp};

/// A timestamp read from a log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParsedTimestamp {
    /// A complete instant: Unix seconds, or a calendar time with its year
    /// and a UTC offset.
    Utc(UtcTimestamp),
    /// A calendar time that does not name an instant on its own: it has no
    /// UTC offset (the source's time zone applies), or no year (inferred
    /// from context), or both. Time normalization resolves it.
    Civil {
        /// The date and time as written.
        datetime: CivilDateTime,
        /// The offset, if the text had one.
        offset: Option<UtcOffset>,
    },
}
