use std::ops::Range;

use logsy_io::{PositionedReader, ResolvedEncoding};
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, FileGeneration, SourceId};
use logsy_search::SearchConfig;

use crate::event_clock::TimestampProblem;
use crate::event_reader::{EventReader, NextEvent};
use crate::{
    EventClock, EventText, FieldExtraction, FieldRule, FieldSource, FieldValue,
    MAX_PREVIEW_TEXT_LEN, NormalizedTimestamp, ParserProfile, PreviewError, PreviewLimit,
    PreviewRecord, PreviewTotals, PreviewValue, Previewed, PreviewedTimestampError, ProfileLimits,
    ProfilePreview, Severity, SeverityExtraction, SourceTimeZone, TimedSource,
};

/// The source to preview a profile on, as a real run would read it.
#[derive(Clone, Copy, Debug)]
pub struct PreviewInput<'a> {
    /// The open source.
    pub reader: &'a PositionedReader,
    /// Its encoding.
    pub encoding: ResolvedEncoding,
    /// Its identity.
    pub source: SourceId,
    /// Its current file generation.
    pub generation: FileGeneration,
    /// The user's time zone for it, over the profile's.
    pub zone: Option<&'a SourceTimeZone>,
    /// The year that year-less timestamps start in, if known.
    pub reference_year: Option<i32>,
}

/// The part of a source to preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewRange {
    /// From the first line.
    Start,
    /// From a chosen line. The preview knows nothing of the lines before it:
    /// lines that continue a record form a headless one, and years that a
    /// format leaves out start at the reference year here.
    From {
        /// The file generation the line is of.
        generation: FileGeneration,
        /// The line's number.
        line: u64,
        /// The line's first byte.
        offset: ByteOffset,
        /// Records that begin at or after this byte are left out.
        end: Option<ByteOffset>,
    },
}

/// How [`preview_profile`] ended.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewOutcome {
    /// The preview.
    Previewed(ProfilePreview),
    /// The token was cancelled.
    Cancelled,
}

/// Reads up to `limit` records of `range` with the profile written in
/// `profile`, which need not be saved anywhere, and says for each what the
/// profile finds and what is wrong.
///
/// It uses the code of the real run (record grouping, [`EventClock`] and the
/// profile's rules), so a preview from the start gives what a timeline or a
/// field search gives for the same records.
///
/// Memory is bounded by the limit, the number of fields and
/// [`MAX_PREVIEW_TEXT_LEN`], besides one line buffer and one record. Run it
/// as a task; `cancel` is checked before every read.
///
/// # Errors
///
/// Returns [`PreviewError::Profile`] for an invalid profile, with its key,
/// line and column, [`PreviewError::StaleGeneration`] for a range of another
/// generation, and [`PreviewError::Read`] if reading fails.
pub fn preview_profile(
    profile: &str,
    limits: &ProfileLimits,
    input: &PreviewInput<'_>,
    range: PreviewRange,
    limit: PreviewLimit,
    config: &SearchConfig,
    cancel: &CancellationToken,
) -> Result<PreviewOutcome, PreviewError> {
    let profile = ParserProfile::parse(profile, limits)?;
    let source = FieldSource {
        reader: input.reader,
        encoding: input.encoding,
        profile: &profile,
        source: input.source,
        generation: input.generation,
    };
    let (mut events, end) = open(&source, range, config)?;
    let mut clock = EventClock::new(&TimedSource {
        source,
        zone: input.zone,
        reference_year: input.reference_year,
    });
    let mut records = Vec::new();
    let complete = loop {
        let event = match events.next_event(cancel)? {
            NextEvent::Event(event) => event,
            NextEvent::End => break true,
            NextEvent::Cancelled => return Ok(PreviewOutcome::Cancelled),
        };
        if end.is_some_and(|end| event.event().span().start() >= end) {
            break true;
        }
        if records.len() == limit.get() {
            break false;
        }
        records.push(preview_record(&event, &profile, &mut clock)?);
    };
    let names = profile.fields().iter().map(FieldRule::name);
    Ok(PreviewOutcome::Previewed(ProfilePreview {
        name: profile.name().to_owned(),
        totals: PreviewTotals::of(&records, names),
        records,
        complete,
    }))
}

/// The reader of `range` and the byte at which it ends.
fn open<'a>(
    source: &FieldSource<'a>,
    range: PreviewRange,
    config: &SearchConfig,
) -> Result<(EventReader<'a>, Option<ByteOffset>), PreviewError> {
    match range {
        PreviewRange::Start => Ok((EventReader::new(source, config)?, None)),
        PreviewRange::From {
            generation,
            line,
            offset,
            end,
        } => {
            if generation != source.generation {
                return Err(PreviewError::StaleGeneration {
                    given: generation,
                    current: source.generation,
                });
            }
            let events = EventReader::starting_at(source, config, offset, line)?;
            Ok((events, end))
        }
    }
}

fn preview_record(
    event: &EventText<'_>,
    profile: &ParserProfile,
    clock: &mut EventClock<'_>,
) -> Result<PreviewRecord, PreviewError> {
    let located = Located(event);
    let fields = profile.fields().iter().map(|rule| located.field(rule));
    Ok(PreviewRecord {
        event: event.event(),
        headless: event.is_headless(),
        truncated: event.is_truncated(),
        timestamp: if profile.timestamp().is_some() {
            located.timestamp(clock)?
        } else {
            Previewed::NotDefined
        },
        severity: located.severity(profile)?,
        fields: fields.collect::<Result<_, _>>()?,
    })
}

/// Extractions of one event, located in the source. The first line starts the
/// event's text, so ranges in it are ranges in the text.
struct Located<'e, 't>(&'e EventText<'t>);

impl Located<'_, '_> {
    fn span(&self, range: Range<usize>) -> Result<ByteSpan, PreviewError> {
        self.0.source_span(range).ok_or(PreviewError::Unmapped {
            event_start: self.0.event().span().start(),
        })
    }

    fn timestamp(
        &self,
        clock: &mut EventClock<'_>,
    ) -> Result<Previewed<NormalizedTimestamp, PreviewedTimestampError>, PreviewError> {
        let (Some(range), placed) = clock.locate(self.0) else {
            return Ok(Previewed::Missing);
        };
        let span = self.span(range)?;
        Ok(match placed {
            Ok(value) => Previewed::Value { value, span },
            Err(TimestampProblem::Missing) => Previewed::Missing,
            Err(TimestampProblem::Invalid(error)) => Previewed::Invalid {
                span,
                error: PreviewedTimestampError::Invalid(error),
            },
            Err(TimestampProblem::Unplaced(error)) => Previewed::Invalid {
                span,
                error: PreviewedTimestampError::Unplaced(error),
            },
        })
    }

    fn severity(
        &self,
        profile: &ParserProfile,
    ) -> Result<Previewed<Severity, &'static str>, PreviewError> {
        let Some(rule) = profile.severity() else {
            return Ok(Previewed::NotDefined);
        };
        let (Some(range), read) = rule.extract_located(self.0.first_line()) else {
            return Ok(Previewed::Missing);
        };
        let span = self.span(range)?;
        Ok(match read {
            SeverityExtraction::Parsed(value) => Previewed::Value { value, span },
            SeverityExtraction::Missing => Previewed::Missing,
            SeverityExtraction::Unrecognized { .. } => Previewed::Invalid {
                span,
                error: "the text is not a level that Logsy knows",
            },
        })
    }

    fn field(
        &self,
        rule: &FieldRule,
    ) -> Result<Previewed<PreviewValue, &'static str>, PreviewError> {
        Ok(match rule.extract(self.0.text()) {
            FieldExtraction::Value { value, span } => Previewed::Value {
                value: shortened(value),
                span: self.span(span)?,
            },
            FieldExtraction::Missing => Previewed::Missing,
            FieldExtraction::Invalid { span, reason } => Previewed::Invalid {
                span: self.span(span)?,
                error: reason,
            },
        })
    }
}

fn shortened(value: FieldValue) -> PreviewValue {
    match value {
        FieldValue::Text(text) if text.len() > MAX_PREVIEW_TEXT_LEN => {
            let end = text.floor_char_boundary(MAX_PREVIEW_TEXT_LEN);
            PreviewValue {
                value: FieldValue::Text(text[..end].to_owned()),
                cut: true,
            }
        }
        value => PreviewValue { value, cut: false },
    }
}
