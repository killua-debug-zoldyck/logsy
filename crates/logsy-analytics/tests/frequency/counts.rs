//! Counts per bucket by severity and by query, checked against values
//! worked out by hand from the source text.

use logsy_analytics::{FrequencyOutcome, UntimedCounts};
use logsy_model::CancellationToken;
use logsy_parser::Severity;

use crate::support::{TempPath, at, buckets, count, profile, query};

const SOURCE: &str = "\
2026-03-01 09:14:59.000 INFO before the range\n\
2026-03-01 09:15:00.000 INFO order 1 placed\n\
2026-03-01 09:15:05.000 WARN order 2 timeout\n\
2026-03-01 09:15:09.999 ERROR order 3 failed\n\
java.lang.Exception: timeout\n\
\tat Example.run timeout again\n\
2026-03-01 09:15:10.000 debug order 4 timeout\n\
2026-03-01 09:15:12.000 NOTALEVEL order 5\n\
2026-03-01 09:15:25.000 FATAL disk full\n\
2026-13-01 09:15:26.000 INFO malformed time\n\
2026-03-01 09:15:30.000 INFO after the range\n";

#[test]
fn severity_and_query_counts_per_bucket_match_the_source() {
    let path = TempPath::with_bytes("counts", SOURCE.as_bytes());
    let profile = profile();
    let queries = [query("timeout", &[]), query("order", &["debug"])];
    let (frequency, reports) = count(
        &[(path.path(), &profile)],
        buckets(30, 10),
        &queries,
        &CancellationToken::new(),
    );

    let buckets = frequency.buckets();
    assert_eq!(buckets.len(), 3);
    assert_eq!((buckets[0].start(), buckets[0].end()), (at(0), at(10)));

    // 09:15:00–09:15:10: INFO order 1, WARN order 2 timeout, ERROR order 3
    // with "timeout" on two continuation lines (one event, counted once).
    let first = &buckets[0];
    assert_eq!(first.total(), 3);
    assert_eq!(first.severities().count(Severity::Info), 1);
    assert_eq!(first.severities().count(Severity::Warning), 1);
    assert_eq!(first.severities().count(Severity::Error), 1);
    assert_eq!(first.severities().unknown(), 0);
    assert_eq!(first.query_counts(), &[2, 3]);

    // 09:15:10–09:15:20: debug order 4 timeout (excluded from query 2 by
    // "debug"), order 5 with an unrecognized level.
    let second = &buckets[1];
    assert_eq!(second.total(), 2);
    assert_eq!(second.severities().count(Severity::Debug), 1);
    assert_eq!(second.severities().unknown(), 1);
    assert_eq!(second.query_counts(), &[1, 1]);

    // 09:15:20–09:15:30: FATAL disk full.
    let third = &buckets[2];
    assert_eq!(third.total(), 1);
    assert_eq!(third.severities().count(Severity::Critical), 1);
    assert_eq!(third.query_counts(), &[0, 0]);

    assert_eq!(frequency.outside_range(), 2);
    assert_eq!(
        frequency.untimed(),
        UntimedCounts {
            invalid: 1,
            ..UntimedCounts::default()
        }
    );
    assert!(matches!(
        reports[0].result,
        Ok(FrequencyOutcome::Counted { events: 9 })
    ));
}

#[test]
fn severity_counts_add_up_to_the_total() {
    let path = TempPath::with_bytes("sum", SOURCE.as_bytes());
    let profile = profile();
    let (frequency, _) = count(
        &[(path.path(), &profile)],
        buckets(30, 10),
        &[],
        &CancellationToken::new(),
    );
    for bucket in frequency.buckets() {
        let severities = bucket.severities();
        let sum: u64 = Severity::ALL
            .iter()
            .map(|level| severities.count(*level))
            .sum::<u64>()
            + severities.unknown();
        assert_eq!(sum, bucket.total());
        assert!(bucket.query_counts().is_empty());
    }
}

#[test]
fn untimed_events_are_counted_by_reason() {
    let text = "orphan line without time\n\
                2026-13-01 09:15:00.000 INFO bad month\n\
                2026-03-01 09:15:01.000 INFO fine\n";
    let path = TempPath::with_bytes("untimed", text.as_bytes());
    let profile = profile();
    let (frequency, _) = count(
        &[(path.path(), &profile)],
        buckets(10, 10),
        &[],
        &CancellationToken::new(),
    );
    assert_eq!(frequency.buckets()[0].total(), 1);
    assert_eq!(
        frequency.untimed(),
        UntimedCounts {
            missing: 1,
            invalid: 1,
            unplaced: 0,
        }
    );
}

#[test]
fn a_profile_without_severity_counts_every_event_as_unknown() {
    let text = "2026-03-01 09:15:01.000 INFO a\n2026-03-01 09:15:02.000 ERROR b\n";
    let path = TempPath::with_bytes("no-severity", text.as_bytes());
    let profile = crate::support::must(
        logsy_parser::ParserProfile::parse(
            "schema_version = 1\nname = \"t\"\n\
             [timestamp]\npattern = '^(?<timestamp>\\S+ \\S+)'\nformat = \"%Y-%m-%d %H:%M:%S.%f\"\ntimezone = \"UTC\"\n",
            &logsy_parser::ProfileLimits::default(),
        ),
        "profile",
    );
    let (frequency, _) = count(
        &[(path.path(), &profile)],
        buckets(10, 10),
        &[],
        &CancellationToken::new(),
    );
    assert_eq!(frequency.buckets()[0].total(), 2);
    assert_eq!(frequency.buckets()[0].severities().unknown(), 2);
}
