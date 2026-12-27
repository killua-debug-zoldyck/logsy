use crate::Severity;

/// Which severities are shown, and whether events without one are: those
/// whose level is missing or not a spelling Logsy knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SeverityFilter {
    /// Indexed by the level's place in [`Severity::ALL`].
    levels: [bool; Severity::ALL.len()],
    unknown: bool,
}

impl SeverityFilter {
    /// Exactly `levels`, and no event without a level.
    pub fn of(levels: &[Severity]) -> Self {
        Self {
            levels: Severity::ALL.map(|level| levels.contains(&level)),
            unknown: false,
        }
    }

    /// `least` and every more severe level, and no event without a level.
    pub fn at_least(least: Severity) -> Self {
        Self {
            levels: Severity::ALL.map(|level| level >= least),
            unknown: false,
        }
    }

    /// The same, with events without a level as well.
    pub fn and_unknown(mut self) -> Self {
        self.unknown = true;
        self
    }

    /// Whether an event of `severity` is shown.
    pub fn allows(&self, severity: Option<Severity>) -> bool {
        match severity {
            None => self.unknown,
            Some(severity) => Severity::ALL
                .iter()
                .zip(self.levels)
                .any(|(level, shown)| shown && *level == severity),
        }
    }
}
