use std::error::Error;
use std::fmt;
use std::ops::{ControlFlow, Range};

use logsy_io::{DecodedText, ReadError};
use logsy_model::{ByteSpan, CancellationToken, EventRef};
use logsy_search::{Query, SearchConfig};

use crate::event_reader::{EventReader, NextEvent};
use crate::{FieldSource, GroupingError, GroupingOutcome, LogicalRecord};

/// One logical event's decoded text, as [`read_events`] hands it over.
#[derive(Debug)]
pub struct EventText<'t> {
    event: EventRef,
    decoded: &'t DecodedText,
    truncated: bool,
    headless: bool,
}

impl<'t> EventText<'t> {
    pub(crate) fn new(record: LogicalRecord, decoded: &'t DecodedText, truncated: bool) -> Self {
        Self {
            event: record.event(),
            decoded,
            truncated,
            headless: record.is_headless(),
        }
    }

    /// Where the event is: its full byte span and its lines.
    pub fn event(&self) -> EventRef {
        self.event
    }

    /// The event's text (UTF-8, whatever the source's encoding), lines
    /// separated by their original terminators. For a truncated event,
    /// only the text of its first bytes.
    pub fn text(&self) -> &str {
        self.decoded.text()
    }

    /// The event's first physical line, without its terminator: where a
    /// profile's timestamp and severity are read.
    pub fn first_line(&self) -> &str {
        let text = self.text();
        let line = text.split('\n').next().unwrap_or(text);
        line.strip_suffix('\r').unwrap_or(line)
    }

    /// Whether any line of the event (without its terminator) is a result of
    /// `query`: include and exclude patterns apply per line, as in search.
    pub fn matches(&self, query: &Query) -> bool {
        self.text()
            .split('\n')
            .any(|line| query.is_match(line.strip_suffix('\r').unwrap_or(line)))
    }

    /// Whether the event is longer than the reader's read limit, so only
    /// its first bytes were read.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Whether the event is made of lines before the first record start, as
    /// [`LogicalRecord::is_headless`] says.
    pub fn is_headless(&self) -> bool {
        self.headless
    }

    /// The source bytes that `range` of [`text`](Self::text) came from, or
    /// `None` if `range` does not lie on character boundaries of the text.
    pub fn source_span(&self, range: Range<usize>) -> Option<ByteSpan> {
        self.decoded.map().source_span(range)
    }
}

/// Reads the logical events of one source (grouped by its profile's record
/// boundary) and hands each one's decoded text to `visit`, in file order,
/// until the end, cancellation, or `visit` asks to stop.
///
/// This is the reading loop shared by field search and metric extraction.
/// An event is read up to the reader's read limit; longer events are read
/// in their first bytes and flagged [`EventText::is_truncated`]. Lines are
/// read with `config`'s chunk and line limits, and `cancel` is checked
/// before every read.
///
/// # Errors
///
/// Returns an [`EventReadError`] if reading or grouping the lines fails, or
/// reading an event's bytes fails.
pub fn read_events(
    input: &FieldSource<'_>,
    config: &SearchConfig,
    cancel: &CancellationToken,
    mut visit: impl FnMut(&EventText<'_>) -> ControlFlow<()>,
) -> Result<GroupingOutcome, EventReadError> {
    let mut events = EventReader::new(input, config)?;
    loop {
        match events.next_event(cancel)? {
            NextEvent::Event(event) => {
                if visit(&event).is_break() {
                    return Ok(GroupingOutcome::Stopped);
                }
            }
            NextEvent::Cancelled => return Ok(GroupingOutcome::Cancelled),
            NextEvent::End => {
                let (records, lines) = events.read_so_far();
                return Ok(GroupingOutcome::Completed { records, lines });
            }
        }
    }
}

/// Why reading a source's events failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum EventReadError {
    /// Reading or grouping the source's lines failed.
    Grouping(GroupingError),
    /// Reading an event's bytes failed.
    Read(ReadError),
}

impl fmt::Display for EventReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grouping(error) => fmt::Display::fmt(error, formatter),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl Error for EventReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Grouping(error) => Some(error),
            Self::Read(error) => Some(error),
        }
    }
}

impl From<GroupingError> for EventReadError {
    fn from(error: GroupingError) -> Self {
        Self::Grouping(error)
    }
}
