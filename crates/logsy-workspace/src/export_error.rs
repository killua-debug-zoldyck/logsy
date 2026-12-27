use std::error::Error;
use std::fmt;
use std::io;
use std::ops::Range;
use std::path::PathBuf;

use logsy_io::ReadError;
use logsy_model::{ByteSpan, FileGeneration, SourceId};

use crate::new_file::NewFileError;

/// Why an export of evidence or chart data, or a redaction preview, failed. Each message says how to
/// fix it. Once the export folder exists, a failure leaves it without its
/// completion mark, so it can never be mistaken for a complete export; Logsy does not delete
/// it.
#[derive(Debug)]
#[non_exhaustive]
pub enum ExportError {
    /// The destination already exists; an export never overwrites.
    DestinationExists {
        /// The destination.
        path: PathBuf,
    },
    /// The export folder or one of its files could not be created.
    Create {
        /// What could not be created.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// Writing to the export failed.
    Write {
        /// The file being written.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// Not every query of an event frequency chart was named.
    QueryNames {
        /// The queries counted.
        queries: usize,
        /// The names given.
        names: usize,
    },
    /// The buckets chosen to export are not among the chart's.
    Buckets {
        /// The buckets chosen, by index.
        chosen: Range<usize>,
        /// The chart's time buckets; `None` for a chart that has none.
        available: Option<usize>,
    },
    /// A record names a source that was not given.
    UnknownSource {
        /// The record's index in the selection.
        record: usize,
        /// The source it names.
        source: SourceId,
    },
    /// A record belongs to another file generation than the open source, so
    /// its span no longer describes the same bytes.
    StaleGeneration {
        /// The record's index in the selection.
        record: usize,
        /// Its source.
        source: SourceId,
        /// The generation the source is open on.
        open: FileGeneration,
        /// The record's generation.
        record_generation: FileGeneration,
    },
    /// The source no longer holds all of a record's bytes (it was truncated
    /// since the record was found).
    RecordUnavailable {
        /// The record's index in the selection.
        record: usize,
        /// The record's span.
        span: ByteSpan,
    },
    /// A line is too long to be searched completely, so its end could hold a
    /// secret that the redaction would let through.
    LineTooLongToRedact {
        /// The record's index in the selection.
        record: usize,
        /// The 1-based physical line.
        line: u64,
        /// The longest line that is searched, in bytes.
        max: usize,
    },
    /// A match could not be mapped back to source bytes. This is a defect in
    /// Logsy, reported rather than exported unredacted.
    UnmappedRedaction {
        /// The record's index in the selection.
        record: usize,
        /// The 1-based physical line.
        line: u64,
    },
    /// Reading a record's bytes failed.
    Read {
        /// The record's index in the selection.
        record: usize,
        /// Why.
        source: ReadError,
    },
}

impl From<NewFileError> for ExportError {
    fn from(error: NewFileError) -> Self {
        match error {
            NewFileError::AlreadyExists { path } => Self::DestinationExists { path },
            NewFileError::Create { path, source } => Self::Create { path, source },
            NewFileError::Write { path, source } => Self::Write { path, source },
        }
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const INCOMPLETE: &str =
            "an export that stops here is incomplete and is not marked complete";
        match self {
            Self::DestinationExists { path } => write!(
                formatter,
                "{} already exists and an export never overwrites anything: choose a new folder",
                path.display()
            ),
            Self::Create { path, source } => {
                write!(formatter, "could not create {}: {source}", path.display())
            }
            Self::Write { path, source } => write!(
                formatter,
                "could not write {}: {source}; {INCOMPLETE}",
                path.display()
            ),
            Self::QueryNames { queries, names } => write!(
                formatter,
                "the chart counts {queries} queries but {names} names were given: name each query"
            ),
            Self::Buckets {
                chosen,
                available: Some(available),
            } => write!(
                formatter,
                "buckets {}..{} are not among the chart's {available} buckets: choose at least \
                 one of them again",
                chosen.start, chosen.end
            ),
            Self::Buckets {
                available: None, ..
            } => write!(
                formatter,
                "this chart has no time buckets to choose from: choose none to export all of it"
            ),
            Self::UnknownSource { record, source } => write!(
                formatter,
                "record {record} belongs to source {}, which is not open; {INCOMPLETE}",
                source.get()
            ),
            Self::StaleGeneration {
                record,
                source,
                open,
                record_generation,
            } => write!(
                formatter,
                "record {record} belongs to generation {} of source {}, which now has generation \
                 {}: the file was rotated or truncated since; select the record again. \
                 {INCOMPLETE}",
                record_generation.get(),
                source.get(),
                open.get()
            ),
            Self::RecordUnavailable { record, span } => write!(
                formatter,
                "the source no longer holds bytes {}..{} of record {record} (it was truncated); \
                 {INCOMPLETE}",
                span.start().get(),
                span.end().get()
            ),
            Self::LineTooLongToRedact { record, line, max } => write!(
                formatter,
                "line {line} of record {record} is longer than the {max} bytes that are searched, \
                 so its end could hold an unredacted secret: remove that record's bookmark, or \
                 choose raw if its secrets may leave as they are. {INCOMPLETE}"
            ),
            Self::UnmappedRedaction { record, line } => write!(
                formatter,
                "a match on line {line} of record {record} could not be located in the source; \
                 please report this defect. {INCOMPLETE}"
            ),
            Self::Read { record, source } => {
                write!(
                    formatter,
                    "reading record {record} failed: {source}; {INCOMPLETE}"
                )
            }
        }
    }
}

impl Error for ExportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Create { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Read { source, .. } => Some(source),
            Self::DestinationExists { .. }
            | Self::QueryNames { .. }
            | Self::Buckets { .. }
            | Self::UnknownSource { .. }
            | Self::StaleGeneration { .. }
            | Self::RecordUnavailable { .. }
            | Self::LineTooLongToRedact { .. }
            | Self::UnmappedRedaction { .. } => None,
        }
    }
}
