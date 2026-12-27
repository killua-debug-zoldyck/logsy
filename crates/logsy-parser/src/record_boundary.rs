/// The rule that decides where one logical event ends and the next begins
/// (see "Record boundary" in `docs/how-it-works/glossary.html`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RecordBoundary {
    /// Every physical line is its own event. The default.
    #[default]
    EveryLine,
    /// An event starts at each line whose text matches the profile's
    /// timestamp pattern; the lines after it without one, such as a stack
    /// trace, belong to it.
    TimestampBoundary,
}

impl RecordBoundary {
    /// Every strategy, in the order they are listed in error messages.
    pub const ALL: [Self; 2] = [Self::EveryLine, Self::TimestampBoundary];

    /// The name written in profiles' `[multiline] strategy`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::EveryLine => "every_line",
            Self::TimestampBoundary => "timestamp_boundary",
        }
    }

    /// The strategy written as `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|boundary| boundary.name() == name)
    }
}
