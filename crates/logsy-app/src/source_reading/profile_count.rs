//! How many of the first records of a file a profile places on the timeline,
//! and why it does not place the others: what a profile's card says.

use logsy_parser::{NormalizationError, Previewed, PreviewedTimestampError, ProfilePreview};

/// What one profile makes of the first records of a file, with no time zone
/// and no year given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProfileCount {
    /// The records it read.
    pub records: u64,
    /// Those of them that it placed on the timeline: read and placed, not
    /// only found.
    pub placed: u64,
    /// Those whose time it read but cannot place without a time zone.
    pub need_zone: u64,
    /// Those whose time it read but cannot place without a year.
    pub need_year: u64,
    /// Those whose time it read but cannot place for another reason, such
    /// as a day that the year does not have.
    pub unplaced_otherwise: u64,
}

impl ProfileCount {
    /// Counts what `preview` read.
    pub(crate) fn of(preview: &ProfilePreview) -> Self {
        let mut count = Self {
            records: preview.totals.records,
            placed: preview.totals.timestamps.read,
            ..Self::default()
        };
        for record in &preview.records {
            let Previewed::Invalid {
                error: PreviewedTimestampError::Unplaced(why),
                ..
            } = &record.timestamp
            else {
                continue;
            };
            let kept = match why {
                NormalizationError::NoTimeZone => &mut count.need_zone,
                NormalizationError::NoReferenceYear => &mut count.need_year,
                _ => &mut count.unplaced_otherwise,
            };
            *kept = kept.saturating_add(1);
        }
        count
    }

    /// The records whose time it read, placed or not.
    pub fn timed(&self) -> u64 {
        self.placed
            .saturating_add(self.need_zone)
            .saturating_add(self.need_year)
            .saturating_add(self.unplaced_otherwise)
    }
}

#[cfg(test)]
mod tests {
    use logsy_model::{CancellationToken, FileGeneration, SourceId};
    use logsy_parser::{
        PreviewInput, PreviewLimit, PreviewOutcome, PreviewRange, ProfileLimits, SearchConfig,
        preview_profile,
    };

    use super::super::test_log::TestLog;
    use super::*;

    fn count(profile: &str, text: &str) -> ProfileCount {
        let log = TestLog::new(text);
        let input = PreviewInput {
            reader: &log.reader,
            encoding: log.encoding,
            source: SourceId::from_raw(1),
            generation: FileGeneration::FIRST,
            zone: None,
            reference_year: None,
        };
        let outcome = preview_profile(
            profile,
            &ProfileLimits::default(),
            &input,
            PreviewRange::Start,
            PreviewLimit::default(),
            &SearchConfig::default(),
            &CancellationToken::new(),
        );
        match outcome {
            Ok(PreviewOutcome::Previewed(preview)) => ProfileCount::of(&preview),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn times_without_a_year_are_counted_apart_from_those_without_a_zone() {
        let without_year = "schema_version = 1\nname = \"Syslog-like\"\n[timestamp]\n\
             pattern = '^(?<timestamp>\\S+ +\\d+ \\S+)'\nformat = \"%b %e %H:%M:%S%z\"\n";
        let text = "Mar  1 09:15:00+0000 a\nMar  1 09:15:01+0000 b\nnoise\n";
        let found = count(without_year, text);
        assert_eq!(found.need_year, 2, "{found:?}");
        assert_eq!((found.placed, found.need_zone, found.timed()), (0, 0, 2));
    }
}
