//! Local times that occur twice or never at a daylight-saving change are
//! flagged with what was chosen.

use logsy_parser::{DstResolution, TimestampNormalizer};

use crate::support::{naive, utc, zone};

#[test]
fn a_repeated_local_time_is_flagged_ambiguous_with_both_instants() {
    // Toronto leaves daylight saving at 02:00 EDT on 1 November 2026, so
    // 01:30 happens at 05:30 UTC (EDT) and again at 06:30 UTC (EST).
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), None);

    let normalized = normalizer
        .normalize(naive(Some(2026), (11, 1), (1, 30, 0)))
        .expect("normalized");

    assert_eq!(normalized.instant(), utc(2026, (11, 1), (5, 30, 0)));
    assert_eq!(
        normalized.dst(),
        DstResolution::Ambiguous {
            later: utc(2026, (11, 1), (6, 30, 0))
        }
    );
}

#[test]
fn a_skipped_local_time_is_flagged_and_moved_past_the_gap() {
    // Toronto enters daylight saving at 02:00 EST on 8 March 2026: 02:30
    // never happens on the clock. It is placed as if the clock had not
    // changed yet (02:30 EST = 07:30 UTC) and flagged.
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), None);

    let normalized = normalizer
        .normalize(naive(Some(2026), (3, 8), (2, 30, 0)))
        .expect("normalized");

    assert_eq!(normalized.instant(), utc(2026, (3, 8), (7, 30, 0)));
    assert_eq!(normalized.dst(), DstResolution::Skipped);
}

#[test]
fn times_beside_the_changes_are_exact() {
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), None);

    let before = normalizer
        .normalize(naive(Some(2026), (11, 1), (0, 59, 59)))
        .expect("before");
    let after = normalizer
        .normalize(naive(Some(2026), (11, 1), (2, 0, 0)))
        .expect("after");

    assert_eq!(before.dst(), DstResolution::Exact);
    assert_eq!(after.dst(), DstResolution::Exact);
    assert_eq!(after.instant(), utc(2026, (11, 1), (7, 0, 0)));
}
