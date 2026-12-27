//! What the Events chart shows: the events per time bucket, or the top
//! occurrences of a field.

/// What the Events chart shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrequencyShape {
    /// The events per time bucket, by level.
    #[default]
    Events,
    /// The most frequent values of the field the count was asked for with.
    TopValues,
}

impl FrequencyShape {
    /// Every shape, in the order the tab offers them.
    pub const ALL: [Self; 2] = [Self::Events, Self::TopValues];

    /// Its name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Self::Events => "Events",
            Self::TopValues => "Top values",
        }
    }
}
