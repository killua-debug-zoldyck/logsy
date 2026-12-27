use crate::source_time_zone::LocalOffset;
use crate::year_inference::YearInference;
use crate::{
    CivilDateTime, DstResolution, NormalizationError, NormalizedTimestamp, ParsedTimestamp,
    SourceTimeZone, UtcOffset,
};

/// Places one source's timestamps on the UTC timeline (the merge needs one
/// timeline).
///
/// - An instant ([`ParsedTimestamp::Utc`]) is kept.
/// - A written offset is applied; it wins over the source's zone.
/// - Otherwise the source's [`SourceTimeZone`] applies, with its daylight
///   saving: a local time that happens twice is placed at its first
///   occurrence and one that never happens is read with the offset before
///   the change; both are flagged in [`NormalizedTimestamp::dst`].
/// - A timestamp without year gets one from a reference year and the order
///   of the source's events: the year rolls over when the month jumps
///   back from December to January (see [`NormalizedTimestamp::inferred_year`]).
///
/// Feed a source's timestamps in file order, since year inference depends
/// on it. What cannot be placed is reported as a [`NormalizationError`].
#[derive(Clone, Debug)]
pub struct TimestampNormalizer<'z> {
    zone: Option<&'z SourceTimeZone>,
    years: YearInference,
}

impl<'z> TimestampNormalizer<'z> {
    /// A normalizer for a source in `zone` (if known) whose year-less
    /// timestamps start in `reference_year` (if known), for example the
    /// year the file was last written.
    pub fn new(zone: Option<&'z SourceTimeZone>, reference_year: Option<i32>) -> Self {
        Self {
            zone,
            years: YearInference::new(reference_year),
        }
    }

    /// Places `timestamp` on the UTC timeline.
    ///
    /// # Errors
    ///
    /// Returns [`NormalizationError::NoTimeZone`] for a timestamp without
    /// offset in a source without zone, [`NormalizationError::NoReferenceYear`]
    /// for a year-less timestamp without reference year,
    /// [`NormalizationError::NoSuchDate`] when the inferred year lacks the
    /// day, and [`NormalizationError::OutOfRange`] beyond the zone
    /// database's range.
    pub fn normalize(
        &mut self,
        timestamp: ParsedTimestamp,
    ) -> Result<NormalizedTimestamp, NormalizationError> {
        let (datetime, offset) = match timestamp {
            ParsedTimestamp::Utc(instant) => {
                return Ok(NormalizedTimestamp {
                    instant,
                    dst: DstResolution::Exact,
                    inferred_year: None,
                });
            }
            ParsedTimestamp::Civil { datetime, offset } => (datetime, offset),
        };
        let (datetime, inferred_year) = self.with_year(datetime)?;
        let (offset, dst) = match offset {
            Some(offset) => (offset, Resolved::Exact),
            None => self.zone_offset(datetime)?,
        };
        let instant = datetime
            .to_utc(offset)
            .ok_or(NormalizationError::OutOfRange)?;
        let dst = match dst {
            Resolved::Exact => DstResolution::Exact,
            Resolved::Skipped => DstResolution::Skipped,
            Resolved::Repeated { later } => DstResolution::Ambiguous {
                later: datetime
                    .to_utc(later)
                    .ok_or(NormalizationError::OutOfRange)?,
            },
        };
        Ok(NormalizedTimestamp {
            instant,
            dst,
            inferred_year,
        })
    }

    /// The date with its year, inferring one if it has none.
    fn with_year(
        &mut self,
        datetime: CivilDateTime,
    ) -> Result<(CivilDateTime, Option<i32>), NormalizationError> {
        if datetime.year().is_some() {
            return Ok((datetime, None));
        }
        let year = self
            .years
            .year_for(datetime.month())
            .ok_or(NormalizationError::NoReferenceYear)?;
        let dated = CivilDateTime::new(
            Some(year),
            datetime.month(),
            datetime.day(),
            datetime.hour(),
            datetime.minute(),
            datetime.second(),
            datetime.nanosecond(),
        )
        .map_err(|_| NormalizationError::NoSuchDate {
            year,
            month: datetime.month(),
            day: datetime.day(),
        })?;
        Ok((dated, Some(year)))
    }

    fn zone_offset(
        &self,
        datetime: CivilDateTime,
    ) -> Result<(UtcOffset, Resolved), NormalizationError> {
        let zone = self.zone.ok_or(NormalizationError::NoTimeZone)?;
        Ok(
            match zone
                .local_offset(datetime)
                .ok_or(NormalizationError::OutOfRange)?
            {
                LocalOffset::Exact(offset) => (offset, Resolved::Exact),
                LocalOffset::Repeated { earlier, later } => (earlier, Resolved::Repeated { later }),
                LocalOffset::Skipped { before } => (before, Resolved::Skipped),
            },
        )
    }
}

/// The daylight-saving decision before the instants are computed.
enum Resolved {
    Exact,
    Repeated { later: UtcOffset },
    Skipped,
}
