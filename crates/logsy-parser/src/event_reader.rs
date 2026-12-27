use logsy_index::LineStream;
use logsy_io::{DecodedText, decode};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken};
use logsy_search::SearchConfig;

use crate::record_grouper::RecordGrouper;
use crate::record_grouping::{NextRecord, next_record};
use crate::{EventReadError, EventText, FieldSource, GroupingError};

/// Reads the logical events of one source one at a time, so that several
/// sources can be read side by side. [`read_events`](crate::read_events) is
/// the loop over it.
///
/// Memory is one line buffer and one event's text.
pub(crate) struct EventReader<'a> {
    input: FieldSource<'a>,
    stream: LineStream<'a>,
    grouper: RecordGrouper<'a>,
    bytes: Vec<u8>,
    decoded: Option<DecodedText>,
    records: u64,
    lines: u64,
}

/// What [`EventReader::next_event`] produced.
pub(crate) enum NextEvent<'t> {
    Event(EventText<'t>),
    End,
    Cancelled,
}

impl<'a> EventReader<'a> {
    /// A reader of `input` from its first line to its length now.
    pub(crate) fn new(
        input: &FieldSource<'a>,
        config: &SearchConfig,
    ) -> Result<Self, EventReadError> {
        Self::starting_at(input, config, input.encoding.content_start, 1)
    }

    /// A reader of `input` from `start`, the start of line `line`, to its
    /// length now.
    pub(crate) fn starting_at(
        input: &FieldSource<'a>,
        config: &SearchConfig,
        start: ByteOffset,
        line: u64,
    ) -> Result<Self, EventReadError> {
        let stream = LineStream::starting_at(
            input.reader,
            input.encoding,
            config.chunk_len(),
            config.max_line_len(),
            start,
            line,
        )
        .map_err(GroupingError::from)?;
        Ok(Self {
            input: *input,
            stream,
            grouper: RecordGrouper::new(input.profile, input.source, input.generation),
            bytes: Vec::new(),
            decoded: None,
            records: 0,
            lines: 0,
        })
    }

    /// The length of the source that will be read.
    pub(crate) fn end(&self) -> u64 {
        self.stream.end()
    }

    /// Events and physical lines read so far.
    pub(crate) fn read_so_far(&self) -> (u64, u64) {
        (self.records, self.lines)
    }

    /// The next event with its text, up to the reader's read limit.
    pub(crate) fn next_event(
        &mut self,
        cancel: &CancellationToken,
    ) -> Result<NextEvent<'_>, EventReadError> {
        let encoding = self.input.encoding.encoding;
        let next = next_record(
            &mut self.stream,
            &mut self.grouper,
            encoding,
            cancel,
            &mut self.lines,
        )?;
        let record = match next {
            NextRecord::Record(record) => record,
            NextRecord::End => return Ok(NextEvent::End),
            NextRecord::Cancelled => return Ok(NextEvent::Cancelled),
        };
        self.records += 1;
        let span = record.event().span();
        let capped = cap(span, self.input.reader.limits().max_read_len() as u64);
        self.input
            .reader
            .read_span(capped, &mut self.bytes)
            .map_err(EventReadError::Read)?;
        let decoded = self
            .decoded
            .insert(decode(encoding, &self.bytes, span.start()));
        Ok(NextEvent::Event(EventText::new(
            record,
            decoded,
            capped != span,
        )))
    }
}

/// `span` shortened to at most `max` bytes.
fn cap(span: ByteSpan, max: u64) -> ByteSpan {
    if span.len() <= max {
        return span;
    }
    // `start + max` is below `end`, so the span stays valid.
    ByteSpan::new(span.start(), ByteOffset::new(span.start().get() + max)).unwrap_or(span)
}
