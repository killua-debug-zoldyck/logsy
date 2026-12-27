use logsy_index::{LineStream, NextLine};
use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteSpan, CancellationToken};

use crate::line_matching::LineMatching;
use crate::segment_readers::SegmentReaders;
use crate::{Query, SearchConfig, SearchError, SearchProgress, SearchSink, SearchSummary};

/// A sink that is also told when a line was cut by the maximum line length,
/// before its matches, so that a segment's counts can be given up to any of
/// its matches.
pub(crate) trait SegmentSink: SearchSink {
    fn on_truncated(&mut self);
}

/// How searching one segment ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SegmentEnd {
    /// Every line of the segment was searched.
    Complete,
    /// The sink asked to stop.
    Stopped,
    /// A token was cancelled.
    Cancelled,
}

/// What the segments of one source search share: the line loop that every
/// segment runs, on a worker or on the searching thread.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SegmentSearch<'s> {
    pub(crate) readers: &'s SegmentReaders<'s>,
    pub(crate) encoding: ResolvedEncoding,
    pub(crate) query: &'s Query,
    pub(crate) config: &'s SearchConfig,
    /// The source length when the search started: no segment reads past it.
    pub(crate) source_len: u64,
}

impl SegmentSearch<'_> {
    /// Searches the lines that start in `segment`, numbered from 1, counts
    /// them in `summary` and passes each match and, about once per read
    /// chunk, the progress (with the segment's own match count) to `sink`.
    ///
    /// Both tokens are checked before every line, and `reads` also before
    /// every read, including while skipping the tail of an overlong line.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::Index`] if the source cannot be read or became
    /// shorter than `source_len`, and [`SearchError::UnmappedMatch`] if a
    /// match cannot be mapped back to source bytes.
    pub(crate) fn run(
        &self,
        segment: ByteSpan,
        reads: &CancellationToken,
        other: &CancellationToken,
        summary: &mut SearchSummary,
        sink: &mut impl SegmentSink,
    ) -> Result<SegmentEnd, SearchError> {
        let tokens = [reads, other];
        self.readers
            .with_reader(|reader| self.run_with(reader, segment, tokens, summary, sink))
    }

    fn run_with(
        &self,
        reader: &PositionedReader,
        segment: ByteSpan,
        [reads, other]: [&CancellationToken; 2],
        summary: &mut SearchSummary,
        sink: &mut impl SegmentSink,
    ) -> Result<SegmentEnd, SearchError> {
        let mut stream = LineStream::segment(
            reader,
            self.encoding,
            self.config.chunk_len(),
            self.config.max_line_len(),
            segment,
            self.source_len,
        )?;
        let mut matching = LineMatching::new(self.query, self.encoding.encoding);
        let report_every = self.config.chunk_len() as u64;
        let mut next_report = segment.start().get().saturating_add(report_every);
        loop {
            if reads.is_cancelled() || other.is_cancelled() {
                return Ok(SegmentEnd::Cancelled);
            }
            let line = match stream.next_line(reads)? {
                NextLine::Line(line) => line,
                NextLine::End => return Ok(SegmentEnd::Complete),
                NextLine::Cancelled => return Ok(SegmentEnd::Cancelled),
            };
            if line.truncated {
                sink.on_truncated();
            }
            if matching.match_line(&line, summary, sink)?.is_break() {
                return Ok(SegmentEnd::Stopped);
            }
            let reached = line.span.end().get();
            if reached >= next_report {
                sink.on_progress(SearchProgress {
                    searched_bytes: reached,
                    total_bytes: self.source_len,
                    matches: summary.matches,
                });
                next_report = reached.saturating_add(report_every);
            }
        }
    }
}
