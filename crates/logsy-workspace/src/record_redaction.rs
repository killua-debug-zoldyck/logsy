use std::ops::{ControlFlow, Range};

use logsy_index::{IndexError, LineStream, NextLine};
use logsy_io::{DecodedText, decode};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, EventRef};

use crate::evidence_source::read_exactly;
use crate::{EvidenceSource, ExportError, RedactionRules};

/// One span to be replaced, or that was: the preview lists these and the
/// export writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redaction<'r> {
    /// The index of the record in the selection.
    pub record: usize,
    /// The 1-based physical line it is on.
    pub line: u64,
    /// The source's bytes that are replaced: one match, or the whole range
    /// that overlapping matches cover together.
    pub span: ByteSpan,
    /// The indexes of every rule that matched in the span, ascending.
    pub rules: Vec<usize>,
    /// The text written instead: that of the match that starts first, and
    /// of the first rule among those.
    pub replacement: &'r str,
}

/// A piece of a redacted record, in order.
pub(crate) enum Piece<'p, 'r> {
    /// Bytes to keep exactly.
    Kept(&'p [u8]),
    /// A span that is replaced.
    Replaced(Redaction<'r>),
}

/// How redacting one record ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordEnd {
    /// The whole record was passed on.
    Complete,
    /// The caller asked to stop.
    Stopped,
    /// The token was cancelled.
    Cancelled,
}

/// Passes record `index`, with every match of `rules` replaced, to `sink`
/// piece by piece. The preview and the export both use it, so what one shows
/// is what the other does.
///
/// Each physical line is searched whole. One that is longer than the rules'
/// maximum line length is an error: exporting it would let its unsearched end
/// through.
pub(crate) fn redact_record<'r>(
    source: &EvidenceSource<'_>,
    index: usize,
    event: EventRef,
    rules: &'r RedactionRules,
    cancel: &CancellationToken,
    sink: &mut dyn FnMut(Piece<'_, 'r>) -> Result<ControlFlow<()>, ExportError>,
) -> Result<RecordEnd, ExportError> {
    /// Room for one more code unit, so that a record cut inside a line of
    /// its own length is still seen whole.
    const UNIT: u64 = 2;
    let (start, end) = (event.span().start().get(), event.span().end().get());
    let unavailable = || ExportError::RecordUnavailable {
        record: index,
        span: event.span(),
    };
    let failed = |error| match error {
        IndexError::Read(source) => ExportError::Read {
            record: index,
            source,
        },
        // The source changed under the reader; the limits used are valid.
        _ => unavailable(),
    };
    let max_line = rules.config().max_line_len();
    let record_len = usize::try_from((end - start).saturating_add(UNIT)).unwrap_or(usize::MAX);
    let chunk = rules
        .config()
        .chunk_len()
        .min(source.reader.limits().max_read_len());
    let mut lines = LineStream::starting_at(
        source.reader,
        source.encoding,
        chunk,
        max_line.min(record_len),
        event.span().start(),
        event.lines().first(),
    )
    .map_err(failed)?;

    // Everything before `at` was passed on.
    let mut at = start;
    while at < end {
        if cancel.is_cancelled() {
            return Ok(RecordEnd::Cancelled);
        }
        let line = match lines.next_line(cancel).map_err(failed)? {
            NextLine::Line(line) if line.span.start().get() < end => line,
            NextLine::Line(_) | NextLine::End => break,
            NextLine::Cancelled => return Ok(RecordEnd::Cancelled),
        };
        let from = line.span.start().get();
        let to = line.span.end().get().min(end);
        // The terminator of the line before.
        match keep(source, index, event, (at, from), cancel, sink)? {
            RecordEnd::Complete => {}
            ended => return Ok(ended),
        }
        let Some(bytes) = usize::try_from(to - from)
            .ok()
            .and_then(|len| line.bytes.get(..len))
        else {
            return Err(ExportError::LineTooLongToRedact {
                record: index,
                line: line.number,
                max: max_line,
            });
        };
        let decoded = decode(source.encoding.encoding, bytes, ByteOffset::new(from));
        let number = line.number;
        for found in redactions(rules, &decoded) {
            let span = decoded.map().source_span(found.text.clone()).ok_or(
                ExportError::UnmappedRedaction {
                    record: index,
                    line: number,
                },
            )?;
            let kept = slice(bytes, from, at.max(from), span.start().get());
            if sink(Piece::Kept(kept))?.is_break() {
                return Ok(RecordEnd::Stopped);
            }
            at = span.end().get();
            let redaction = Redaction {
                record: index,
                line: number,
                span,
                replacement: rules
                    .rules()
                    .get(found.first_rule)
                    .map_or("", |rule| rule.replacement.as_str()),
                rules: found.rules,
            };
            if sink(Piece::Replaced(redaction))?.is_break() {
                return Ok(RecordEnd::Stopped);
            }
        }
        let rest = slice(bytes, from, at.max(from), to);
        if sink(Piece::Kept(rest))?.is_break() {
            return Ok(RecordEnd::Stopped);
        }
        at = to;
    }
    // The terminator of the last line, if the record includes it. A source
    // that ended early fails here, because the bytes cannot be read.
    keep(source, index, event, (at, end), cancel, sink)
}

/// Passes on the source's bytes `range`, exactly.
fn keep<'r>(
    source: &EvidenceSource<'_>,
    index: usize,
    event: EventRef,
    range: (u64, u64),
    cancel: &CancellationToken,
    sink: &mut dyn FnMut(Piece<'_, 'r>) -> Result<ControlFlow<()>, ExportError>,
) -> Result<RecordEnd, ExportError> {
    let mut stopped = false;
    let read = read_exactly(source, index, event, range, cancel, |bytes| {
        stopped |= sink(Piece::Kept(bytes))?.is_break();
        Ok(())
    })?;
    Ok(match (read, stopped) {
        (false, _) => RecordEnd::Cancelled,
        (true, true) => RecordEnd::Stopped,
        (true, false) => RecordEnd::Complete,
    })
}

/// The bytes `start..end` of a line whose `bytes` begin at `origin`.
fn slice(bytes: &[u8], origin: u64, start: u64, end: u64) -> &[u8] {
    let index = |offset: u64| usize::try_from(offset - origin).unwrap_or(usize::MAX);
    bytes.get(index(start)..index(end)).unwrap_or_default()
}

/// The text range that overlapping matches cover together.
struct Found {
    text: Range<usize>,
    /// The rule that gives the replacement.
    first_rule: usize,
    rules: Vec<usize>,
}

/// The redactions of one line, in order. Overlapping matches are joined, so
/// no part of any match is kept; matches that only touch stay apart.
fn redactions(rules: &RedactionRules, line: &DecodedText) -> Vec<Found> {
    let mut matches: Vec<(usize, usize, usize)> = Vec::new();
    for (rule, matcher) in rules.matchers().iter().enumerate() {
        let ControlFlow::Continue(()) = matcher.for_each_match(line.text(), |range| {
            // An empty match is nothing to hide.
            if !range.is_empty() {
                matches.push((range.start, rule, range.end));
            }
            ControlFlow::<std::convert::Infallible>::Continue(())
        });
    }
    matches.sort_unstable();
    let mut found: Vec<Found> = Vec::new();
    for (start, rule, end) in matches {
        match found.last_mut() {
            Some(last) if start < last.text.end => {
                last.text.end = last.text.end.max(end);
                last.rules.push(rule);
            }
            _ => found.push(Found {
                text: start..end,
                first_rule: rule,
                rules: vec![rule],
            }),
        }
    }
    for redaction in &mut found {
        redaction.rules.sort_unstable();
        redaction.rules.dedup();
    }
    found
}
