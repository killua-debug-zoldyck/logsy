//! How far one pass over some sources is, told from the last value read,
//! for the bar of the Metrics tab.

use logsy_analytics::TimedSource;
use logsy_model::SourceId;

/// How far one pass over some sources is, from the last value read: the
/// sources are read one after the other, in order.
pub(super) struct ReadSoFar {
    /// Each source with the bytes of those before it.
    starts: Vec<(SourceId, u64)>,
}

impl ReadSoFar {
    pub(super) fn new(inputs: &[TimedSource<'_>]) -> Self {
        let mut before = 0u64;
        let starts = inputs
            .iter()
            .map(|input| {
                let start = before;
                before = before.saturating_add(crate::source_reading::len(input));
                (input.source.source, start)
            })
            .collect();
        Self { starts }
    }

    /// The bytes read once a value ending at `end` of `source` was read.
    pub(super) fn at(&self, source: SourceId, end: u64) -> u64 {
        let start = self.starts.iter().find(|(one, _)| *one == source);
        start.map_or(0, |(_, start)| start.saturating_add(end))
    }
}
