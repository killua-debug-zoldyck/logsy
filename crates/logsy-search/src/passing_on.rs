use std::ops::ControlFlow;

use logsy_model::{ByteSpan, CancellationToken};

use crate::segment_buffer::SegmentBuffer;
use crate::segment_search::{SegmentEnd, SegmentSearch, SegmentSink};
use crate::{SearchError, SearchMatch, SearchOutcome, SearchProgress, SearchSink, SearchSummary};

/// Hands the segments of one source, in source order, to the caller's sink:
/// line numbers moved on by the lines of the earlier segments, match counts
/// added up, and the summary covering exactly what was handed over. Progress
/// only grows because a segment reports the ends of its own lines, which
/// come after every earlier segment's.
pub(crate) struct PassingOn<'k, S> {
    sink: &'k mut S,
    cancel: &'k CancellationToken,
    /// Everything handed over so far.
    total: SearchSummary,
}

impl<'k, S: SearchSink> PassingOn<'k, S> {
    pub(crate) fn new(
        sink: &'k mut S,
        cancel: &'k CancellationToken,
        total: SearchSummary,
    ) -> Self {
        Self {
            sink,
            cancel,
            total,
        }
    }

    /// Everything handed over so far.
    pub(crate) fn total(&self) -> SearchSummary {
        self.total
    }

    /// Hands over the next segment, as a worker found it, with its counts.
    /// The token is checked before each line with matches and at the end, so
    /// a search cancelled from a match ends after that match's line, as if
    /// one thread searched the source; the sink's `Break` ends it at once.
    /// Returns `Break` with the outcome when the search ends here.
    pub(crate) fn hand_over(
        &mut self,
        found: SegmentBuffer,
        counts: SearchSummary,
    ) -> ControlFlow<SearchOutcome> {
        let before = self.total;
        let mut progress = found.progress.iter().peekable();
        let mut line = 0;
        let mut truncated = 0;
        for (index, held) in found.matches.iter().enumerate() {
            while let Some(&&(at, reached)) = progress.peek()
                && at <= index
            {
                self.report(reached, before.matches + at as u64);
                progress.next();
            }
            if held.found.line_number != line {
                if self.cancel.is_cancelled() {
                    let through = self.through(before, line, truncated, index);
                    return ControlFlow::Break(SearchOutcome::Cancelled(through));
                }
                line = held.found.line_number;
                truncated = held.truncated_lines;
            }
            let moved = SearchMatch {
                line_number: before.lines + held.found.line_number,
                ..held.found
            };
            if self.sink.on_match(moved).is_break() {
                let through = self.through(before, line, truncated, index + 1);
                return ControlFlow::Break(SearchOutcome::Stopped(through));
            }
        }
        for &(at, reached) in progress {
            self.report(reached, before.matches + at as u64);
        }
        if self.cancel.is_cancelled() {
            let through = self.through(before, line, truncated, found.matches.len());
            return ControlFlow::Break(SearchOutcome::Cancelled(through));
        }
        self.total = add(before, counts);
        ControlFlow::Continue(())
    }

    /// Searches `segment` on this thread, handing each match straight over:
    /// for the first segment, and for a segment with more matches than a
    /// worker keeps. `halt` stops it like the caller's token.
    ///
    /// # Errors
    ///
    /// As for [`SegmentSearch::run`].
    pub(crate) fn search_here(
        &mut self,
        search: &SegmentSearch<'_>,
        segment: ByteSpan,
        halt: &CancellationToken,
    ) -> Result<ControlFlow<SearchOutcome>, SearchError> {
        let before = self.total;
        let mut counts = SearchSummary::default();
        let cancel = self.cancel;
        let mut direct = Direct {
            passing_on: self,
            before,
        };
        let end = search.run(segment, cancel, halt, &mut counts, &mut direct)?;
        self.total = add(before, counts);
        Ok(match end {
            SegmentEnd::Complete => ControlFlow::Continue(()),
            SegmentEnd::Stopped => ControlFlow::Break(SearchOutcome::Stopped(self.total)),
            SegmentEnd::Cancelled => ControlFlow::Break(SearchOutcome::Cancelled(self.total)),
        })
    }

    /// The counts of everything before the segment and of its lines up to
    /// `line`, of which `truncated` were cut, with `matches` of its matches.
    fn through(
        &self,
        before: SearchSummary,
        line: u64,
        truncated: u64,
        matches: usize,
    ) -> SearchSummary {
        add(
            before,
            SearchSummary {
                lines: line,
                matches: matches as u64,
                truncated_lines: truncated,
                searched_bytes: 0,
            },
        )
    }

    fn report(&mut self, reached: u64, matches: u64) {
        self.sink.on_progress(SearchProgress {
            searched_bytes: reached,
            total_bytes: self.total.searched_bytes,
            matches,
        });
    }
}

/// The counts of `before` and then `segment`; the source length is
/// `before`'s.
fn add(before: SearchSummary, segment: SearchSummary) -> SearchSummary {
    SearchSummary {
        lines: before.lines + segment.lines,
        matches: before.matches + segment.matches,
        truncated_lines: before.truncated_lines + segment.truncated_lines,
        searched_bytes: before.searched_bytes,
    }
}

/// Hands a segment searched on this thread straight to the caller's sink.
struct Direct<'p, 'k, S> {
    passing_on: &'p mut PassingOn<'k, S>,
    before: SearchSummary,
}

impl<S: SearchSink> SearchSink for Direct<'_, '_, S> {
    fn on_match(&mut self, found: SearchMatch) -> ControlFlow<()> {
        self.passing_on.sink.on_match(SearchMatch {
            line_number: self.before.lines + found.line_number,
            ..found
        })
    }

    fn on_progress(&mut self, progress: SearchProgress) {
        self.passing_on.report(
            progress.searched_bytes,
            self.before.matches + progress.matches,
        );
    }
}

impl<S: SearchSink> SegmentSink for Direct<'_, '_, S> {
    fn on_truncated(&mut self) {}
}
