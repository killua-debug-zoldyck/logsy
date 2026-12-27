use std::error::Error;
use std::fmt;

use logsy_model::{ByteSpan, EventRef};

use crate::{FieldValue, NormalizationError, NormalizedTimestamp, Severity, TimestampError};

/// Most bytes of a text value that a preview keeps. Longer values are cut
/// and flagged; their span is still that of the whole value.
pub const MAX_PREVIEW_TEXT_LEN: usize = 1_024;

/// What a profile makes of part of a source.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePreview {
    /// The profile's name.
    pub name: String,
    /// The records, in file order.
    pub records: Vec<PreviewRecord>,
    /// What was found and what was wrong, over these records.
    pub totals: PreviewTotals,
    /// Whether the records are all there are in the chosen part; otherwise
    /// the limit ended the preview.
    pub complete: bool,
}

/// What a profile makes of one record.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewRecord {
    /// The record: its bytes and lines.
    pub event: EventRef,
    /// Whether it is made of lines before the first record start. In a
    /// preview from a chosen line, the record they belong to may begin
    /// before that line.
    pub headless: bool,
    /// Whether it is longer than the read limit and was read in part.
    pub truncated: bool,
    /// When it happened.
    pub timestamp: Previewed<NormalizedTimestamp, PreviewedTimestampError>,
    /// Its level. The error says what is wrong in words.
    pub severity: Previewed<Severity, &'static str>,
    /// The profile's fields, in its order. The error says why the text is not
    /// a value of the field's type.
    pub fields: Vec<Previewed<PreviewValue, &'static str>>,
}

/// One extraction of a preview.
#[derive(Clone, Debug, PartialEq)]
pub enum Previewed<T, E> {
    /// The value.
    Value {
        /// What was read.
        value: T,
        /// The source bytes it was read from.
        span: ByteSpan,
    },
    /// The pattern matches nothing in the record.
    Missing,
    /// The pattern matches, but the text is not usable.
    Invalid {
        /// The source bytes of that text.
        span: ByteSpan,
        /// What is wrong with it.
        error: E,
    },
    /// The profile has no rule for this.
    NotDefined,
}

impl<T, E> Previewed<T, E> {
    /// The value, if there is one.
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Value { value, .. } => Some(value),
            Self::Missing | Self::Invalid { .. } | Self::NotDefined => None,
        }
    }
}

/// A field's value in a preview.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewValue {
    /// The value; a long text is cut to [`MAX_PREVIEW_TEXT_LEN`] bytes.
    pub value: FieldValue,
    /// Whether it was cut.
    pub cut: bool,
}

/// Why a timestamp in a preview is not usable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewedTimestampError {
    /// The text is not written in the profile's format.
    Invalid(TimestampError),
    /// The text is a time, but not one that can be placed on the timeline.
    Unplaced(NormalizationError),
}

impl fmt::Display for PreviewedTimestampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => error.fmt(formatter),
            Self::Unplaced(error) => error.fmt(formatter),
        }
    }
}

impl Error for PreviewedTimestampError {}

/// Totals over the records of a preview, by kind of result. A rule that the
/// profile does not define counts nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreviewTotals {
    /// Records previewed.
    pub records: u64,
    /// Records made of lines before the first record start.
    pub headless: u64,
    /// Records read in part.
    pub truncated: u64,
    /// Timestamps.
    pub timestamps: TimestampTotals,
    /// Severities.
    pub severities: SeverityTotals,
    /// Each field, in the order of the profile.
    pub fields: Vec<FieldTotals>,
}

/// Timestamps by kind of result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimestampTotals {
    /// Read and placed on the timeline.
    pub read: u64,
    /// The pattern matches nothing.
    pub missing: u64,
    /// Not written in the profile's format.
    pub invalid: u64,
    /// Read, but without a place on the timeline.
    pub unplaced: u64,
}

/// Severities by kind of result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeverityTotals {
    /// A level Logsy knows.
    pub read: u64,
    /// The pattern matches nothing.
    pub missing: u64,
    /// Not a spelling of a level that Logsy knows.
    pub unrecognized: u64,
}

/// One field by kind of result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldTotals {
    /// The field's name.
    pub name: String,
    /// Records with a value.
    pub values: u64,
    /// Records without one.
    pub missing: u64,
    /// Records whose text is not a value of the field's type.
    pub invalid: u64,
}

impl PreviewTotals {
    /// Totals of `records`, whose fields are named `names`.
    pub(crate) fn of<'a>(records: &[PreviewRecord], names: impl Iterator<Item = &'a str>) -> Self {
        let named = |name: &str| FieldTotals {
            name: name.to_owned(),
            ..FieldTotals::default()
        };
        let mut totals = Self {
            fields: names.map(named).collect(),
            ..Self::default()
        };
        for record in records {
            totals.add(record);
        }
        totals
    }

    fn add(&mut self, record: &PreviewRecord) {
        self.records += 1;
        self.headless += u64::from(record.headless);
        self.truncated += u64::from(record.truncated);
        match &record.timestamp {
            Previewed::Value { .. } => self.timestamps.read += 1,
            Previewed::Missing => self.timestamps.missing += 1,
            Previewed::Invalid { error, .. } => match error {
                PreviewedTimestampError::Invalid(_) => self.timestamps.invalid += 1,
                PreviewedTimestampError::Unplaced(_) => self.timestamps.unplaced += 1,
            },
            Previewed::NotDefined => {}
        }
        match &record.severity {
            Previewed::Value { .. } => self.severities.read += 1,
            Previewed::Missing => self.severities.missing += 1,
            Previewed::Invalid { .. } => self.severities.unrecognized += 1,
            Previewed::NotDefined => {}
        }
        for (field, total) in record.fields.iter().zip(&mut self.fields) {
            match field {
                Previewed::Value { .. } => total.values += 1,
                Previewed::Missing => total.missing += 1,
                Previewed::Invalid { .. } => total.invalid += 1,
                Previewed::NotDefined => {}
            }
        }
    }
}
