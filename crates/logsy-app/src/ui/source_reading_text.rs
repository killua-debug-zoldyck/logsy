//! What the setup of a source says in words: how many of the first records
//! a profile places on the timeline, and an example line of each built-in
//! profile.

use logsy_parser::BuiltinProfile;

use super::number_text::grouped;
use crate::ProfileCount;

/// Whether a counted profile has no time to place or complete.
pub(super) fn card_count_is_quiet(count: &ProfileCount) -> bool {
    count.records > 0 && count.timed() == 0
}

/// "100 of 100 on the timeline", "0 of 100 · 100 need a time zone",
/// "0 of 100 · no time found". What is placed is what is read and placed,
/// not what is found (review finding #9).
pub(super) fn card_count(count: &ProfileCount) -> String {
    let records = count.records;
    if records == 0 {
        return "no records at the start of the file".to_owned();
    }
    let placed = format!("{} of {}", grouped(count.placed), grouped(records));
    if count.timed() == 0 {
        return format!("{placed} · no time found");
    }
    let mut parts = vec![if count.placed == records {
        format!("{placed} on the timeline")
    } else {
        placed
    }];
    let need = |count: u64, what: &str| {
        let verb = if count == 1 { "needs" } else { "need" };
        format!("{} {verb} {what}", grouped(count))
    };
    if count.need_zone > 0 {
        parts.push(need(count.need_zone, "a time zone"));
    }
    if count.need_year > 0 {
        parts.push(need(count.need_year, "a year"));
    }
    if count.unplaced_otherwise > 0 {
        parts.push(need(count.unplaced_otherwise, "another date"));
    }
    parts.join(" · ")
}

/// A line that `builtin` reads, as its card shows it.
pub(super) fn example(builtin: BuiltinProfile) -> &'static str {
    match builtin {
        BuiltinProfile::GenericText => "2026-03-01 09:15:00.123 INFO Service started",
        BuiltinProfile::GenericTextUtc => "2026-03-01 09:15:00.123Z [INFO] Service started",
        BuiltinProfile::GenericIso8601 => "2026-03-01T09:15:00.123Z INFO Service started",
        BuiltinProfile::JsonLines => "{\"timestamp\":\"2026-03-01T09:15:00Z\",\"level\":\"info\"}",
        BuiltinProfile::SerilogText => "2026-03-01 09:15:00.123 +01:00 [INF] Service started",
        BuiltinProfile::Log4j => "2026-03-01 09:15:00,123 INFO  [main] com.example.App - Started",
        BuiltinProfile::IisW3c => "2026-03-01 09:15:00 10.0.0.1 GET /orders - 443 - 10.0.0.2 …",
        BuiltinProfile::NginxAccess => {
            "192.0.2.10 - - [01/Mar/2026:10:15:00 +0100] \"GET / HTTP/1.1\""
        }
        BuiltinProfile::NginxError => "2026/03/01 09:15:01 [error] 1234#1235: *7 open() failed",
    }
}

#[cfg(test)]
mod tests {
    use logsy_parser::{ProfileLimits, TimestampExtraction};

    use super::*;

    fn count(records: u64, placed: u64, need_zone: u64, need_year: u64) -> ProfileCount {
        ProfileCount {
            records,
            placed,
            need_zone,
            need_year,
            unplaced_otherwise: 0,
        }
    }

    #[test]
    fn a_card_says_how_many_records_are_placed_and_why_not_the_others() {
        let cases = [
            (count(100, 100, 0, 0), "100 of 100 on the timeline"),
            (count(100, 0, 100, 0), "0 of 100 · 100 need a time zone"),
            (count(100, 0, 0, 0), "0 of 100 · no time found"),
            (
                count(1_200, 40, 1, 2),
                "40 of 1,200 · 1 needs a time zone · 2 need a year",
            ),
            (count(0, 0, 0, 0), "no records at the start of the file"),
        ];
        for (count, expected) in cases {
            assert_eq!(card_count(&count), expected);
        }
    }

    #[test]
    fn only_no_time_found_counts_are_quiet() {
        assert!(card_count_is_quiet(&count(100, 0, 0, 0)));
        for count in [
            count(100, 0, 100, 0),
            count(100, 0, 0, 100),
            count(100, 100, 0, 0),
            count(100, 1, 0, 0),
            count(0, 0, 0, 0),
            ProfileCount {
                unplaced_otherwise: 100,
                ..count(100, 0, 0, 0)
            },
        ] {
            assert!(!card_count_is_quiet(&count), "{count:?}");
        }
    }

    #[test]
    fn the_example_of_each_profile_has_a_time_it_reads() {
        for builtin in BuiltinProfile::ALL {
            let profile = builtin.load(&ProfileLimits::default());
            let Some(rule) = profile.as_ref().ok().and_then(|one| one.timestamp()) else {
                panic!("{builtin:?} has no timestamp rule");
            };
            let line = example(builtin);
            assert_ne!(rule.extract(line), TimestampExtraction::Missing, "{line}");
        }
    }
}
