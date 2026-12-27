use logsy_index::{BoundarySearch, LineScanner, LineStream, NextLine};
use logsy_io::{PositionedReader, ResolvedEncoding, decode};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken};

use crate::{ContextRequest, SearchConfig, SearchError, SearchMatch};

/// One line shown around a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextLine {
    /// The 1-based line number.
    pub number: u64,
    /// The line's content in the source, terminator excluded.
    pub span: ByteSpan,
    /// The decoded text, at most the configured maximum line length of
    /// source bytes; invalid bytes appear as U+FFFD.
    pub text: String,
    /// Whether `text` covers only the start of a longer line.
    pub truncated: bool,
}

/// The lines around a match, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchContext {
    /// The context lines, the match line included.
    pub lines: Vec<ContextLine>,
    /// The position of the match line in `lines`.
    pub match_index: usize,
    /// Whether fewer lines before the match were found than requested
    /// because a previous line is longer than the maximum line length, so its
    /// start was beyond the scan limit. Reaching the start of the source is
    /// not a cut.
    pub before_cut_short: bool,
}

/// Reads the lines around `found`, a match in `reader`'s source: up to
/// `request.before()` lines before its line and `request.after()` after it.
/// Fewer are returned at the edges of the source.
///
/// Lines before are found by scanning back from the match line, at most the
/// maximum line length per line; lines from there on are read with a
/// [`LineStream`]. Each line's text is decoded like a searched line. Work is
/// bounded by the request: at most 201 lines of at most the maximum line
/// length.
///
/// # Errors
///
/// Returns [`SearchError::Index`] if reading fails, or if the source no
/// longer has the match's line where the match says (it changed since the
/// search).
pub fn match_context(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    found: &SearchMatch,
    request: ContextRequest,
    config: &SearchConfig,
) -> Result<MatchContext, SearchError> {
    let mut scanner = LineScanner::new(config.chunk_len())?;
    let mut start = found.line.start();
    let mut first_number = found.line_number;
    let mut before_cut_short = false;
    for _ in 0..request.before() {
        if start.get() <= encoding.content_start.get() || first_number <= 1 {
            break;
        }
        // The byte before a line start is part of the previous line's
        // terminator, which belongs to that line.
        let previous = ByteOffset::new(start.get() - 1);
        match scanner.line_start_containing(
            reader,
            encoding,
            previous,
            config.max_line_len() as u64,
        )? {
            BoundarySearch::Found(line_start) => {
                start = line_start;
                first_number -= 1;
            }
            BoundarySearch::BeyondScanLimit | BoundarySearch::EndOfSource => {
                before_cut_short = true;
                break;
            }
        }
    }

    let match_index = (found.line_number - first_number) as usize;
    let wanted = match_index + 1 + request.after() as usize;
    // Bounded by the request, so the context read is not cancellable.
    let never = CancellationToken::new();
    let mut stream = LineStream::starting_at(
        reader,
        encoding,
        config.chunk_len(),
        config.max_line_len(),
        start,
        first_number,
    )?;
    let mut lines = Vec::with_capacity(wanted);
    while lines.len() < wanted {
        let NextLine::Line(line) = stream.next_line(&never)? else {
            break;
        };
        lines.push(ContextLine {
            number: line.number,
            span: line.span,
            text: decode(encoding.encoding, line.bytes, line.span.start())
                .text()
                .to_owned(),
            truncated: line.truncated,
        });
    }
    if lines.get(match_index).map(|line| line.span) != Some(found.line) {
        return Err(SearchError::Index(logsy_index::IndexError::SourceChanged {
            offset: found.line.start(),
        }));
    }
    Ok(MatchContext {
        lines,
        match_index,
        before_cut_short,
    })
}
