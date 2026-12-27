use logsy_index::{IndexError, StreamLine};
use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteSpan, CancellationToken};

use crate::line_matching::LineMatching;
use crate::{Query, SearchConfig, SearchError, SearchOutcome, SearchSink, SearchSummary};

/// Searches within earlier results: runs `query` on just the given lines of
/// `reader`'s source, as (line number, line span) pairs in order, for
/// example from
/// [`SearchResults::lines_of`](crate::SearchResults::lines_of), and passes
/// each match to `sink`.
///
/// Each line is read directly by its span, at most the maximum line length
/// of it (longer lines are counted as truncated), so the cost depends on the
/// result lines, not on the file. A line number repeated consecutively is
/// searched once. Results kept under a result cap can be refined only as far
/// as they were kept. `cancel` is checked before every line.
///
/// # Errors
///
/// Returns [`SearchError::Read`] if reading fails and
/// [`SearchError::Index`] if a line is no longer where it was (the source
/// shrank since the earlier search).
pub fn refine_lines(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    lines: impl IntoIterator<Item = (u64, ByteSpan)>,
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    sink: &mut impl SearchSink,
) -> Result<SearchOutcome, SearchError> {
    let mut summary = SearchSummary {
        searched_bytes: reader.current_len()?,
        ..SearchSummary::default()
    };
    let mut matching = LineMatching::new(query, encoding.encoding);
    let mut buf = vec![0_u8; config.max_line_len()];
    let mut previous = None;
    for (number, span) in lines {
        if cancel.is_cancelled() {
            return Ok(SearchOutcome::Cancelled(summary));
        }
        if previous.replace(number) == Some(number) {
            continue;
        }
        let want = usize::try_from(span.len()).map_or(buf.len(), |len| len.min(buf.len()));
        let read = reader.read_at(span.start(), &mut buf[..want])?;
        if read < want {
            return Err(SearchError::Index(IndexError::SourceChanged {
                offset: span.start(),
            }));
        }
        let line = StreamLine {
            number,
            span,
            bytes: &buf[..want],
            truncated: (want as u64) < span.len(),
        };
        if matching.match_line(&line, &mut summary, sink)?.is_break() {
            return Ok(SearchOutcome::Stopped(summary));
        }
    }
    Ok(SearchOutcome::Complete(summary))
}
