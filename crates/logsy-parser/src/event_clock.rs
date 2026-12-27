use std::ops::Range;

use crate::{
    EventText, NormalizationError, NormalizedTimestamp, TimedSource, TimestampError,
    TimestampExtraction, TimestampNormalizer, TimestampRule,
};

/// Why an event could not be placed on the UTC timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untimed {
    /// The profile has no timestamp rule, or the event's first line does
    /// not match it.
    Missing,
    /// The timestamp text is malformed.
    Invalid,
    /// The timestamp cannot be placed: no time zone, no reference year, or
    /// out of range.
    Unplaced,
}

/// Events that could not be placed on the timeline, by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UntimedCounts {
    /// Without a timestamp: the profile has none, or the event's first line
    /// does not match it.
    pub missing: u64,
    /// With a malformed timestamp.
    pub invalid: u64,
    /// With a timestamp that could not be placed (no time zone, no
    /// reference year, out of range).
    pub unplaced: u64,
}

impl UntimedCounts {
    /// Counts one event more for `reason`.
    pub fn add(&mut self, reason: Untimed) {
        let count = match reason {
            Untimed::Missing => &mut self.missing,
            Untimed::Invalid => &mut self.invalid,
            Untimed::Unplaced => &mut self.unplaced,
        };
        *count = count.saturating_add(1);
    }
}

/// Places one source's events on the UTC timeline, in file order: the
/// profile's timestamp rule on each event's first line, normalized with the
/// source's zone (or else the profile's) and reference year.
#[derive(Clone, Debug)]
pub struct EventClock<'a> {
    rule: Option<&'a TimestampRule>,
    normalizer: TimestampNormalizer<'a>,
}

impl<'a> EventClock<'a> {
    /// A clock for `input`'s events.
    pub fn new(input: &TimedSource<'a>) -> Self {
        let rule = input.source.profile.timestamp();
        let zone = input.zone.or_else(|| rule.and_then(TimestampRule::zone));
        Self {
            rule,
            normalizer: TimestampNormalizer::new(zone, input.reference_year),
        }
    }

    /// When `event` happened. Ask in file order, because a missing year is
    /// inferred from the events asked about before.
    ///
    /// # Errors
    ///
    /// Returns why the event has no place on the timeline.
    pub fn place(&mut self, event: &EventText<'_>) -> Result<NormalizedTimestamp, Untimed> {
        self.locate(event).1.map_err(|problem| match problem {
            TimestampProblem::Missing => Untimed::Missing,
            TimestampProblem::Invalid(_) => Untimed::Invalid,
            TimestampProblem::Unplaced(_) => Untimed::Unplaced,
        })
    }

    /// The same, with the exact problem and the place of the timestamp in the
    /// event's first line, if there is one.
    pub(crate) fn locate(
        &mut self,
        event: &EventText<'_>,
    ) -> (
        Option<Range<usize>>,
        Result<NormalizedTimestamp, TimestampProblem>,
    ) {
        let Some(rule) = self.rule else {
            return (None, Err(TimestampProblem::Missing));
        };
        let (span, extraction) = rule.extract_located(event.first_line());
        let placed = match extraction {
            TimestampExtraction::Parsed(parsed) => self
                .normalizer
                .normalize(parsed)
                .map_err(TimestampProblem::Unplaced),
            TimestampExtraction::Invalid { error, .. } => Err(TimestampProblem::Invalid(error)),
            TimestampExtraction::Missing => Err(TimestampProblem::Missing),
        };
        (span, placed)
    }
}

/// [`Untimed`] with the reason in full.
pub(crate) enum TimestampProblem {
    Missing,
    Invalid(TimestampError),
    Unplaced(NormalizationError),
}
