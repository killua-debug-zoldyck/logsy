use std::ops::ControlFlow;

use crate::segment_search::SegmentSink;
use crate::{SearchMatch, SearchProgress, SearchSink};

/// Most matches one segment keeps while it waits for the earlier segments,
/// **provisional**: it bounds a waiting segment's memory (56 bytes a match,
/// so 3.5 MiB) whatever the query. A segment that finds more is searched
/// again on the searching thread, which passes its matches straight on. A
/// one-letter search of a `log-gen` log finds about 44,000 matches in a
/// segment of 1 MiB, below the bound.
pub(crate) const MAX_SEGMENT_MATCHES: usize = 64 * 1024;

/// Most progress reports one segment keeps; later ones replace the last, so
/// progress stays in order but coarser. With the default lengths a segment
/// has about 17.
const MAX_SEGMENT_PROGRESS: usize = 256;

/// A match found in a segment, numbered within it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HeldMatch {
    pub(crate) found: SearchMatch,
    /// How many lines of the segment up to the match's line were cut.
    pub(crate) truncated_lines: u64,
}

/// What a worker found in one segment, held until every earlier segment has
/// been passed on.
#[derive(Debug, Default)]
pub(crate) struct SegmentBuffer {
    pub(crate) matches: Vec<HeldMatch>,
    /// Progress reports: how many matches came before each, and the bytes
    /// reached.
    pub(crate) progress: Vec<(usize, u64)>,
    truncated_lines: u64,
}

impl SearchSink for SegmentBuffer {
    /// Keeps the match, or stops the segment once it holds
    /// [`MAX_SEGMENT_MATCHES`].
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        if self.matches.len() == MAX_SEGMENT_MATCHES {
            return ControlFlow::Break(());
        }
        self.matches.push(HeldMatch {
            found,
            truncated_lines: self.truncated_lines,
        });
        ControlFlow::Continue(())
    }

    fn on_progress(&mut self, progress: SearchProgress) {
        let report = (self.matches.len(), progress.searched_bytes);
        if self.progress.len() == MAX_SEGMENT_PROGRESS {
            self.progress.pop();
        }
        self.progress.push(report);
    }
}

impl SegmentSink for SegmentBuffer {
    fn on_truncated(&mut self) {
        self.truncated_lines += 1;
    }
}

#[cfg(test)]
mod tests {
    use logsy_model::{ByteOffset, ByteSpan};

    use super::*;

    fn found(line_number: u64) -> SearchMatch {
        let at = ByteOffset::new(line_number);
        let span = ByteSpan::new(at, at).unwrap_or_else(|error| panic!("{error}"));
        SearchMatch {
            line_number,
            line: span,
            matched: span,
            pattern: 0,
        }
    }

    #[test]
    fn a_segment_keeps_at_most_its_bound_of_matches() {
        let mut buffer = SegmentBuffer::default();
        for number in 0..MAX_SEGMENT_MATCHES as u64 {
            assert!(buffer.on_match(found(number)).is_continue());
        }
        assert!(buffer.on_match(found(0)).is_break());
        assert!(buffer.on_match(found(0)).is_break());
        assert_eq!(buffer.matches.len(), MAX_SEGMENT_MATCHES);
    }

    #[test]
    fn a_segment_keeps_at_most_its_bound_of_progress_reports_ending_with_the_latest() {
        let mut buffer = SegmentBuffer::default();
        for reached in 1..=1_000 {
            buffer.on_progress(SearchProgress {
                searched_bytes: reached,
                total_bytes: 1_000,
                matches: 0,
            });
        }
        assert_eq!(buffer.progress.len(), MAX_SEGMENT_PROGRESS);
        assert_eq!(buffer.progress.last(), Some(&(0, 1_000)));
        assert!(buffer.progress.windows(2).all(|pair| pair[0].1 < pair[1].1));
    }

    #[test]
    fn each_match_knows_how_many_lines_were_cut_before_it() {
        let mut buffer = SegmentBuffer::default();
        let _ = buffer.on_match(found(1));
        buffer.on_truncated();
        let _ = buffer.on_match(found(2));
        let cut: Vec<u64> = buffer
            .matches
            .iter()
            .map(|held| held.truncated_lines)
            .collect();
        assert_eq!(cut, vec![0, 1]);
    }
}
