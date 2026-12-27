use logsy_parser::Severity;

/// Event counts by severity: one per level, and one for events without a
/// recognized level (no severity rule, no match, or an unknown spelling).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeverityCounts {
    levels: [u64; 6],
    unknown: u64,
}

impl SeverityCounts {
    /// Counts one event of `level`, or of no recognized level.
    pub(crate) fn add(&mut self, level: Option<Severity>) {
        let count = match level {
            Some(level) => &mut self.levels[slot(level)],
            None => &mut self.unknown,
        };
        *count = count.saturating_add(1);
    }

    /// Events of `level`.
    pub fn count(&self, level: Severity) -> u64 {
        self.levels[slot(level)]
    }

    /// Events without a recognized level.
    pub fn unknown(&self) -> u64 {
        self.unknown
    }
}

fn slot(level: Severity) -> usize {
    match level {
        Severity::Trace => 0,
        Severity::Debug => 1,
        Severity::Info => 2,
        Severity::Warning => 3,
        Severity::Error => 4,
        Severity::Critical => 5,
    }
}
