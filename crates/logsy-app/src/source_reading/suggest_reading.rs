//! Which built-in profile reads a log best. A suggestion only: the user
//! chooses.

use std::time::UNIX_EPOCH;

use logsy_io::{PositionedReader, ResolvedEncoding, SourceEvidence};
use logsy_model::{CancellationToken, FileGeneration, SourceId};
use logsy_parser::{
    BuiltinProfile, PreviewInput, PreviewLimit, PreviewOutcome, PreviewRange, PreviewTotals,
    ProfileLimits, SearchConfig, UtcTimestamp, preview_profile,
};

use super::ProfileCount;

/// How much of the start of a file a suggestion reads: nothing behind it is
/// looked at, so that a profile that groups lines by their timestamps cannot
/// read a whole file of another format as one record. **Provisional**: the
/// maintainer must confirm it.
pub(crate) const SAMPLE_BYTES: u64 = 64 * 1024;

/// What Logsy suggests for one source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadingSuggestion {
    /// The built-in profile that reads the start of the file best; `None` if
    /// none reads a timestamp there.
    pub profile: Option<BuiltinProfile>,
    /// Whether that profile finds timestamps without offset, so that a time
    /// zone is needed.
    pub needs_zone: bool,
    /// The year, in UTC, in which the file was last written, for timestamps
    /// that are written without one.
    pub file_year: Option<i32>,
    /// The records of the sample that the profile read; 0 without a profile.
    pub records: u64,
    /// Those of them whose timestamp it read, placed on the timeline or not.
    pub timed: u64,
    /// Those of them that it placed on the timeline, with no time zone and
    /// no year given.
    pub placed: u64,
    /// What each built-in profile makes of the same records, in the order of
    /// [`BuiltinProfile::ALL`], so that every one can be shown with its
    /// count.
    pub counts: [ProfileCount; BuiltinProfile::ALL.len()],
}

impl ReadingSuggestion {
    /// What `builtin` makes of the first records.
    pub fn count(&self, builtin: BuiltinProfile) -> ProfileCount {
        let place = BuiltinProfile::ALL.iter().position(|one| *one == builtin);
        place
            .and_then(|place| self.counts.get(place).copied())
            .unwrap_or_default()
    }

    /// Whether the suggested profile can be used as it is: its times need
    /// neither a time zone nor a year, so that "Use all suggestions" can set
    /// it (review finding #10).
    pub fn is_complete(&self) -> bool {
        self.profile.is_some_and(|builtin| {
            let count = self.count(builtin);
            count.need_zone == 0 && count.need_year == 0 && count.placed > 0
        })
    }
}

/// Previews each built-in profile on the first records. It reads the file, so
/// call it on a worker. `None` if `cancel` was cancelled.
///
/// # Errors
///
/// Returns why the file cannot be read.
pub(crate) fn suggest_reading(
    reader: &PositionedReader,
    encoding: ResolvedEncoding,
    source: SourceId,
    generation: FileGeneration,
    limits: &ProfileLimits,
    config: &SearchConfig,
    cancel: &CancellationToken,
) -> Result<Option<ReadingSuggestion>, String> {
    let file_year = last_written_year(reader)?;
    let start_of_file = reader.ending_at(SAMPLE_BYTES);
    let start_of_file = start_of_file.map_err(|error| error.to_string())?;
    let reader = &start_of_file;
    let input = PreviewInput {
        reader,
        encoding,
        source,
        generation,
        zone: None,
        reference_year: None,
    };
    let mut best: Option<(Score, BuiltinProfile, u64)> = None;
    let mut counts = [ProfileCount::default(); BuiltinProfile::ALL.len()];
    // Every profile is previewed, also one that finds no timestamp, so that
    // each card has its count (review finding #9).
    for (builtin, count) in BuiltinProfile::ALL.into_iter().zip(&mut counts) {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let outcome = preview_profile(
            builtin.text(),
            limits,
            &input,
            PreviewRange::Start,
            PreviewLimit::default(),
            config,
            cancel,
        );
        let PreviewOutcome::Previewed(preview) = outcome.map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        *count = ProfileCount::of(&preview);
        let score = Score::of(&preview.totals);
        // The first of equals stays, in the order of the profiles.
        if score.timed > 0 && best.is_none_or(|(first, ..)| score > first) {
            best = Some((score, builtin, preview.totals.records));
        }
    }
    if cancel.is_cancelled() {
        return Ok(None);
    }
    let Some((score, builtin, records)) = best else {
        return Ok(Some(ReadingSuggestion {
            file_year,
            counts,
            ..ReadingSuggestion::default()
        }));
    };
    let suggestion = ReadingSuggestion {
        profile: Some(builtin),
        needs_zone: false,
        file_year,
        records,
        timed: score.timed,
        placed: score.placed,
        counts,
    };
    let needs_zone = suggestion.count(builtin).need_zone > 0;
    Ok(Some(ReadingSuggestion {
        needs_zone,
        ..suggestion
    }))
}

/// How well a profile reads the first records; the fields are compared in
/// this order. Events placed on the timeline come first, so that a profile
/// that reads times it cannot place does not win over one that places them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    /// Timestamps placed on the timeline.
    placed: u64,
    /// Timestamps read, placed or waiting for a zone or a year.
    timed: u64,
    severities: u64,
}

impl Score {
    fn of(totals: &PreviewTotals) -> Self {
        let timestamps = totals.timestamps;
        Self {
            placed: timestamps.read,
            timed: timestamps.read.saturating_add(timestamps.unplaced),
            severities: totals.severities.read,
        }
    }
}

fn last_written_year(reader: &PositionedReader) -> Result<Option<i32>, String> {
    let evidence = SourceEvidence::of(reader).map_err(|error| error.to_string())?;
    let modified = evidence.identity.snapshot.modified;
    let since = modified.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    let at = since
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .and_then(|seconds| UtcTimestamp::from_unix(seconds, 0));
    // Written as ISO 8601, so the year is the first four digits.
    Ok(at.and_then(|at| at.to_string().get(..4)?.parse().ok()))
}

#[cfg(test)]
mod tests {
    use super::super::test_log::TestLog;
    use super::*;

    fn suggest(text: &str) -> ReadingSuggestion {
        let log = TestLog::new(text);
        let suggested = suggest_reading(
            &log.reader,
            log.encoding,
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            &ProfileLimits::default(),
            &SearchConfig::default(),
            &CancellationToken::new(),
        );
        match suggested {
            Ok(Some(suggestion)) => suggestion,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn each_format_is_recognised_and_says_whether_it_needs_a_zone() {
        use BuiltinProfile as B;
        let cases = [
            (
                B::GenericText,
                true,
                "2026-03-01 09:15:00.123 INFO started\n2026-03-01 09:15:01.000 ERROR x\n  at a\n",
            ),
            (
                B::GenericTextUtc,
                false,
                "2026-03-01 09:15:00.123Z INFO started\n2026-03-01 09:15:01.000Z ERROR x\n  at a\n",
            ),
            (
                B::GenericIso8601,
                false,
                "2026-03-01T09:15:00.123+01:00 INFO started\n",
            ),
            (
                B::JsonLines,
                false,
                "{\"timestamp\":\"2026-03-01T09:15:00.123Z\",\"level\":\"info\"}\n",
            ),
            (
                B::SerilogText,
                false,
                "2026-03-01 09:15:00.123 +01:00 [INF] started\n",
            ),
            (
                B::Log4j,
                true,
                "2026-03-01 09:15:00,123 INFO  [main] a.B - started\n",
            ),
            (
                B::IisW3c,
                false,
                "#Software: x\n2026-03-01 09:15:00 10.0.0.1 GET / - 80 - 10.0.0.2 a - 200 0 0 5\n",
            ),
            (
                B::NginxAccess,
                false,
                "10.0.0.1 - - [01/Mar/2026:09:15:00 +0000] \"GET / HTTP/1.1\" 200 1 \"-\" \"a\"\n",
            ),
            (
                B::NginxError,
                true,
                "2026/03/01 09:15:00 [error] 1#2: *3 broken\n",
            ),
        ];
        for (expected, needs_zone, text) in cases {
            let suggestion = suggest(text);
            assert_eq!(suggestion.profile, Some(expected), "{text}");
            assert_eq!(suggestion.needs_zone, needs_zone, "{text}");
        }
    }

    #[test]
    fn events_placed_on_the_timeline_rank_before_timestamps_read() {
        // Generic timestamped text reads three times that it cannot place;
        // ISO 8601 reads one, which it places, and wins.
        let text = "2026-03-01T09:15:00.000+01:00 INFO placed\n\
                    2026-03-01 09:15:01.000 INFO a\n\
                    2026-03-01 09:15:02.000 INFO b\n\
                    2026-03-01 09:15:03.000 INFO c\n";
        let suggestion = suggest(text);
        assert_eq!(suggestion.profile, Some(BuiltinProfile::GenericIso8601));
        assert!(!suggestion.needs_zone);
        assert_eq!(
            (suggestion.records, suggestion.timed, suggestion.placed),
            (1, 1, 1)
        );
    }

    #[test]
    fn the_suggestion_keeps_how_much_of_the_sample_it_reads_and_places() {
        let text = "2025-01-01 00:00:00.000 [INFORMATION] WEB-04 a\n".repeat(7);
        let suggestion = suggest(&text);
        assert_eq!(suggestion.profile, Some(BuiltinProfile::GenericText));
        assert!(suggestion.needs_zone);
        assert_eq!(
            (suggestion.records, suggestion.timed, suggestion.placed),
            (7, 7, 0)
        );
        let none = suggest("alpha\n");
        assert_eq!((none.records, none.timed, none.placed), (0, 0, 0));
    }

    #[test]
    fn times_with_a_trailing_z_are_read_as_utc_and_every_event_placed() {
        let text = (0..7)
            .map(|n| {
                format!(
                    "2025-01-01 00:00:0{n}.000Z [INFORMATION] WEB-04 w3wp[4004] PUT /orders \
                     time-taken-ms=2080\n"
                )
            })
            .collect::<String>();
        let suggestion = suggest(&text);
        assert_eq!(suggestion.profile, Some(BuiltinProfile::GenericTextUtc));
        assert!(!suggestion.needs_zone);
        assert_eq!(
            (suggestion.records, suggestion.timed, suggestion.placed),
            (7, 7, 7)
        );
    }

    /// `count` lines in the owner's format, each time followed by `after`.
    fn web_log(count: u32, after: &str) -> String {
        (0..count)
            .map(|n| {
                format!(
                    "2025-01-01 00:00:{:02}.000{after} [INFORMATION] WEB-04 PUT /orders/{n} \
                     time-taken-ms=2080\n",
                    n % 60
                )
            })
            .collect()
    }

    #[test]
    fn every_profile_is_counted_by_what_it_places_on_the_timeline() {
        let suggestion = suggest(&web_log(150, "Z"));
        let count = |builtin| suggestion.count(builtin);
        let utc = count(BuiltinProfile::GenericTextUtc);
        assert_eq!((utc.records, utc.placed, utc.need_zone), (100, 100, 0));
        // It finds every time, and places none of them without a zone.
        let generic = count(BuiltinProfile::GenericText);
        assert_eq!(
            (generic.records, generic.placed, generic.need_zone),
            (100, 0, 100)
        );
        assert_eq!(generic.need_year, 0);
        let iso = count(BuiltinProfile::GenericIso8601);
        assert_eq!((iso.placed, iso.need_zone, iso.timed()), (0, 0, 0));
        // Also those that find no timestamp in the sample are counted.
        let nginx = count(BuiltinProfile::NginxAccess);
        assert!(nginx.records > 0, "{nginx:?}");
        assert_eq!(nginx.timed(), 0);
    }

    #[test]
    fn a_suggestion_is_complete_only_if_its_profile_places_every_time_it_reads() {
        let place = |count: ProfileCount| {
            let mut found = ReadingSuggestion {
                profile: Some(BuiltinProfile::GenericText),
                ..ReadingSuggestion::default()
            };
            found.counts[0] = count;
            found.is_complete()
        };
        let count = |placed, need_zone, need_year| ProfileCount {
            records: 10,
            placed,
            need_zone,
            need_year,
            unplaced_otherwise: 0,
        };
        assert!(place(count(10, 0, 0)));
        assert!(!place(count(4, 6, 0)), "some need a time zone");
        assert!(!place(count(4, 0, 6)), "some need a year");
        assert!(!place(count(0, 0, 0)), "nothing placed");
        assert!(!ReadingSuggestion::default().is_complete(), "no profile");
    }

    #[test]
    fn nothing_is_suggested_for_noise_but_the_year_of_the_file() {
        let suggestion = suggest("alpha\nbeta 12:00\n\n");
        assert_eq!(suggestion.profile, None);
        assert!(!suggestion.needs_zone);
        let now = logsy_parser::UtcTimestamp::from_unix(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0)),
            0,
        );
        let year = now.and_then(|now| now.to_string().get(..4)?.parse().ok());
        assert_eq!(suggestion.file_year, year);
    }

    #[test]
    fn only_the_start_of_a_file_is_looked_at() {
        let mut text = "noise\n".repeat(20_000);
        text.push_str("2026-03-01 09:15:00.123 INFO late\n");
        assert_eq!(suggest(&text).profile, None);
    }

    #[test]
    fn records_that_start_after_the_first_part_are_not_read() {
        let line = "2026-03-01 09:15:00.123 INFO a\n";
        let mut text = "2026/03/01 09:15:00 [error] 1#2: *3 broken\n".repeat(2);
        text.push_str(line);
        text.push_str(&"noise\n".repeat(20_000));
        // Read, these would make the other profile win.
        text.push_str(&line.repeat(20));
        assert_eq!(suggest(&text).profile, Some(BuiltinProfile::NginxError));
    }

    #[test]
    fn a_cancelled_suggestion_ends_without_one() {
        let log = TestLog::new("2026-03-01 09:15:00.123 INFO a\n");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let suggested = suggest_reading(
            &log.reader,
            log.encoding,
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            &ProfileLimits::default(),
            &SearchConfig::default(),
            &cancel,
        );
        assert_eq!(suggested, Ok(None));
    }
}
