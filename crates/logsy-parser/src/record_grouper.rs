use logsy_model::{
    ByteSpan, EventRef, FileGeneration, LineRange, ModelError, Provenance, SourceId,
};

use crate::{LogicalRecord, ParserProfile, RecordBoundary};

/// Groups consecutive physical lines into logical records by a profile's
/// [`RecordBoundary`]. It holds only the open record's first span and line
/// numbers, never text, so its memory does not depend on record size.
pub(crate) struct RecordGrouper<'p> {
    profile: &'p ParserProfile,
    source: SourceId,
    generation: FileGeneration,
    open: Option<OpenRecord>,
}

struct OpenRecord {
    span: ByteSpan,
    first_line: u64,
    last_line: u64,
    headless: bool,
}

impl<'p> RecordGrouper<'p> {
    pub(crate) fn new(
        profile: &'p ParserProfile,
        source: SourceId,
        generation: FileGeneration,
    ) -> Self {
        Self {
            profile,
            source,
            generation,
            open: None,
        }
    }

    /// Whether the profile needs each line's text to find boundaries.
    pub(crate) fn needs_text(&self) -> bool {
        self.profile.record_boundary() != RecordBoundary::EveryLine
    }

    /// Adds line `number` at `span`, with `text` (its decoded content, or
    /// any text when [`needs_text`](Self::needs_text) is false). Returns the
    /// record this line closed, if any.
    pub(crate) fn push_line(
        &mut self,
        number: u64,
        span: ByteSpan,
        text: &str,
    ) -> Result<Option<LogicalRecord>, ModelError> {
        if self.starts_record(text) {
            let closed = self.take()?;
            self.open = Some(OpenRecord {
                span,
                first_line: number,
                last_line: number,
                headless: false,
            });
            return Ok(closed);
        }
        match &mut self.open {
            Some(open) => {
                open.span = ByteSpan::new(open.span.start(), span.end())?;
                open.last_line = number;
            }
            None => {
                self.open = Some(OpenRecord {
                    span,
                    first_line: number,
                    last_line: number,
                    headless: true,
                });
            }
        }
        Ok(None)
    }

    /// Closes and returns the open record, if any.
    pub(crate) fn take(&mut self) -> Result<Option<LogicalRecord>, ModelError> {
        let Some(open) = self.open.take() else {
            return Ok(None);
        };
        // Line numbers only increase, so the count is at least 1.
        let lines = LineRange::new(open.first_line, open.last_line - open.first_line + 1)?;
        Ok(Some(LogicalRecord {
            event: EventRef::new(
                Provenance::new(self.source, self.generation, open.span),
                lines,
            ),
            headless: open.headless,
        }))
    }

    fn starts_record(&self, text: &str) -> bool {
        match self.profile.record_boundary() {
            RecordBoundary::EveryLine => true,
            RecordBoundary::TimestampBoundary => self
                .profile
                .timestamp()
                .is_some_and(|rule| rule.pattern().capture(text).is_some()),
        }
    }
}
