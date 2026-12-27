use std::ops::{ControlFlow, Range};

use logsy_index::StreamLine;
use logsy_io::{CowText, SourceEncoding, decode_borrowed};

use crate::{Query, SearchError, SearchMatch, SearchSink, SearchSummary};

/// Runs a query on one line at a time and reports its matches: the step that
/// searching a source and searching within results share.
pub(crate) struct LineMatching<'q> {
    query: &'q Query,
    encoding: SourceEncoding,
    /// Reused between lines to order the matches of several patterns.
    scratch: Vec<(Range<usize>, usize)>,
}

impl<'q> LineMatching<'q> {
    pub(crate) fn new(query: &'q Query, encoding: SourceEncoding) -> Self {
        Self {
            query,
            encoding,
            scratch: Vec::new(),
        }
    }

    /// Counts `line` in `summary` and passes each match to `sink`. Returns
    /// `Break` if the sink asked to stop.
    ///
    /// A valid UTF-8 line is matched in place, without a copy; any other
    /// line is decoded first. Both give the same matches.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::UnmappedMatch`] if a match cannot be mapped
    /// back to source bytes.
    pub(crate) fn match_line(
        &mut self,
        line: &StreamLine<'_>,
        summary: &mut SearchSummary,
        sink: &mut impl SearchSink,
    ) -> Result<ControlFlow<()>, SearchError> {
        let text = decode_borrowed(self.encoding, line.bytes, line.span.start());
        self.match_text(&text, line, summary, sink)
    }

    /// [`match_line`](Self::match_line) on `text`, the text of `line`.
    pub(crate) fn match_text(
        &mut self,
        text: &CowText<'_>,
        line: &StreamLine<'_>,
        summary: &mut SearchSummary,
        sink: &mut impl SearchSink,
    ) -> Result<ControlFlow<()>, SearchError> {
        summary.lines += 1;
        summary.truncated_lines += u64::from(line.truncated);
        let flow = self
            .query
            .for_each_match(text.text(), &mut self.scratch, |pattern, range| {
                let Some(matched) = text.source_span(range) else {
                    return ControlFlow::Break(Stop::Unmapped);
                };
                summary.matches += 1;
                sink.on_match(SearchMatch {
                    line_number: line.number,
                    line: line.span,
                    matched,
                    pattern,
                })
                .map_break(|()| Stop::Caller)
            });
        match flow {
            ControlFlow::Continue(()) => Ok(ControlFlow::Continue(())),
            ControlFlow::Break(Stop::Caller) => Ok(ControlFlow::Break(())),
            ControlFlow::Break(Stop::Unmapped) => Err(SearchError::UnmappedMatch {
                line_start: line.span.start(),
            }),
        }
    }
}

/// Why matching a line stopped early.
enum Stop {
    Caller,
    Unmapped,
}
