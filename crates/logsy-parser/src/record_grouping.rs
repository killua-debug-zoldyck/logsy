use std::error::Error;
use std::fmt;
use std::ops::ControlFlow;

use logsy_index::{IndexError, LineStream, NextLine};
use logsy_io::{SourceEncoding, decode};
use logsy_model::{CancellationToken, FileGeneration, ModelError, SourceId};

use crate::record_grouper::RecordGrouper;
use crate::{LogicalRecord, ParserProfile};

/// How [`group_records`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupingOutcome {
    /// Every line up to the stream's end was grouped.
    Completed {
        /// Records reported.
        records: u64,
        /// Physical lines read.
        lines: u64,
    },
    /// The token was cancelled; records reported so far stand.
    Cancelled,
    /// The caller's `visit` asked to stop.
    Stopped,
}

/// Groups the physical lines of `stream` into logical records by the
/// profile's record boundary and reports each, in order, to `visit`.
///
/// With [`RecordBoundary::EveryLine`](crate::RecordBoundary::EveryLine)
/// each line is a record. With
/// [`RecordBoundary::TimestampBoundary`](crate::RecordBoundary::TimestampBoundary)
/// a record starts at each line whose decoded text matches the profile's
/// timestamp pattern (valid or not: a malformed timestamp still marks a
/// record), and the lines after it without one, such as a stack trace,
/// belong to it. Lines before the first such line form one headless record.
///
/// Each record keeps its full byte span (first line's start to last line's
/// content end, terminators between lines included) and its line range, so
/// no byte of a stack trace is lost. Memory is bounded by the stream's own
/// buffers: grouping keeps spans and line numbers, not text, and decodes
/// one line at a time. A line longer than the stream's maximum is matched
/// on its first bytes. The token is checked by the stream before every
/// read.
///
/// The last record is reported when the stream ends; for a source that is
/// still growing it may gain lines later (a partial record).
///
/// # Errors
///
/// Returns [`GroupingError::Index`] if reading lines fails, including a
/// source that shrank, and [`GroupingError::Model`] if a span or line
/// range cannot be represented.
pub fn group_records(
    stream: &mut LineStream<'_>,
    encoding: SourceEncoding,
    profile: &ParserProfile,
    source: SourceId,
    generation: FileGeneration,
    cancel: &CancellationToken,
    mut visit: impl FnMut(LogicalRecord) -> ControlFlow<()>,
) -> Result<GroupingOutcome, GroupingError> {
    let mut grouper = RecordGrouper::new(profile, source, generation);
    let (mut records, mut lines) = (0_u64, 0_u64);
    loop {
        match next_record(stream, &mut grouper, encoding, cancel, &mut lines)? {
            NextRecord::Record(record) => {
                records += 1;
                if visit(record).is_break() {
                    return Ok(GroupingOutcome::Stopped);
                }
            }
            NextRecord::End => return Ok(GroupingOutcome::Completed { records, lines }),
            NextRecord::Cancelled => return Ok(GroupingOutcome::Cancelled),
        }
    }
}

/// What [`next_record`] produced.
pub(crate) enum NextRecord {
    Record(LogicalRecord),
    End,
    Cancelled,
}

/// Reads lines of `stream` into `grouper` until they complete a record, and
/// counts them in `lines`. The last record is completed by the stream's end.
/// After a cancellation, calling again goes on where this call stopped.
pub(crate) fn next_record(
    stream: &mut LineStream<'_>,
    grouper: &mut RecordGrouper<'_>,
    encoding: SourceEncoding,
    cancel: &CancellationToken,
    lines: &mut u64,
) -> Result<NextRecord, GroupingError> {
    loop {
        let line = match stream.next_line(cancel)? {
            NextLine::Line(line) => line,
            NextLine::End => {
                return Ok(grouper.take()?.map_or(NextRecord::End, NextRecord::Record));
            }
            NextLine::Cancelled => return Ok(NextRecord::Cancelled),
        };
        *lines += 1;
        let closed = if grouper.needs_text() {
            let decoded = decode(encoding, line.bytes, line.span.start());
            grouper.push_line(line.number, line.span, decoded.text())?
        } else {
            grouper.push_line(line.number, line.span, "")?
        };
        if let Some(record) = closed {
            return Ok(NextRecord::Record(record));
        }
    }
}

/// Why grouping failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum GroupingError {
    /// Reading the source's lines failed.
    Index(IndexError),
    /// A record's span or line range could not be represented.
    Model(ModelError),
}

impl fmt::Display for GroupingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(error) => fmt::Display::fmt(error, formatter),
            Self::Model(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl Error for GroupingError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Index(error) => Some(error),
            Self::Model(error) => Some(error),
        }
    }
}

impl From<IndexError> for GroupingError {
    fn from(error: IndexError) -> Self {
        Self::Index(error)
    }
}

impl From<ModelError> for GroupingError {
    fn from(error: ModelError) -> Self {
        Self::Model(error)
    }
}
