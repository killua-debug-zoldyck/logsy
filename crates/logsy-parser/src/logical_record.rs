use logsy_model::EventRef;

/// One logical event found by record grouping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LogicalRecord {
    pub(crate) event: EventRef,
    pub(crate) headless: bool,
}

impl LogicalRecord {
    /// Where the record is: its full byte span and its lines.
    pub fn event(&self) -> EventRef {
        self.event
    }

    /// Whether the record is made of lines before the source's first
    /// record start, such as the tail of a stack trace whose head is in an
    /// older, rotated file. Such a record has no timestamp of its own.
    pub fn is_headless(&self) -> bool {
        self.headless
    }
}
