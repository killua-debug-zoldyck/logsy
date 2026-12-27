use crate::{FieldSource, SourceTimeZone};

/// One source to analyse over time: the open source with its profile, and
/// what places its timestamps on the UTC timeline.
#[derive(Clone, Copy, Debug)]
pub struct TimedSource<'a> {
    /// The open source, its encoding, identity and profile.
    pub source: FieldSource<'a>,
    /// The source's time zone for timestamps written without an offset;
    /// when `None`, the profile's `timezone` applies, if it has one.
    pub zone: Option<&'a SourceTimeZone>,
    /// The year that year-less timestamps start in, if known (for example
    /// the year the file was last written).
    pub reference_year: Option<i32>,
}
