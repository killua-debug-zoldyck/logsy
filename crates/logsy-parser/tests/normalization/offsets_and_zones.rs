//! Offsets and naive source zones normalize to UTC; a naive timestamp
//! without a zone is flagged, not guessed.

use logsy_parser::{DstResolution, NormalizationError, ParsedTimestamp, TimestampNormalizer};

use crate::support::{naive, utc, with_offset, zone};

#[test]
fn utc_instants_pass_through_unchanged() {
    let instant = utc(2026, (12, 17), (10, 0, 0));
    let mut normalizer = TimestampNormalizer::new(None, None);

    let normalized = normalizer
        .normalize(ParsedTimestamp::Utc(instant))
        .expect("normalized");

    assert_eq!(normalized.instant(), instant);
    assert_eq!(normalized.dst(), DstResolution::Exact);
    assert_eq!(normalized.inferred_year(), None);
}

#[test]
fn a_written_offset_wins_over_the_source_zone() {
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), Some(2026));

    let normalized = normalizer
        .normalize(with_offset(None, (12, 17), (11, 0, 0), 3600))
        .expect("normalized");

    assert_eq!(normalized.instant(), utc(2026, (12, 17), (10, 0, 0)));
    assert_eq!(normalized.inferred_year(), Some(2026));
}

#[test]
fn naive_timestamps_use_the_source_zone_and_its_daylight_saving() {
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), None);

    let winter = normalizer
        .normalize(naive(Some(2026), (12, 17), (10, 0, 0)))
        .expect("winter");
    let summer = normalizer
        .normalize(naive(Some(2026), (7, 1), (10, 0, 0)))
        .expect("summer");

    assert_eq!(winter.instant(), utc(2026, (12, 17), (15, 0, 0)));
    assert_eq!(summer.instant(), utc(2026, (7, 1), (14, 0, 0)));
    assert_eq!(winter.dst(), DstResolution::Exact);
}

#[test]
fn fixed_offset_and_utc_zones_apply_to_naive_timestamps() {
    let kolkata = zone("+05:30");
    let utc_zone = zone("UTC");

    let east = TimestampNormalizer::new(Some(&kolkata), None)
        .normalize(naive(Some(2026), (12, 17), (15, 30, 0)))
        .expect("fixed");
    let zero = TimestampNormalizer::new(Some(&utc_zone), None)
        .normalize(naive(Some(2026), (12, 17), (10, 0, 0)))
        .expect("utc");

    assert_eq!(east.instant(), utc(2026, (12, 17), (10, 0, 0)));
    assert_eq!(zero.instant(), utc(2026, (12, 17), (10, 0, 0)));
}

#[test]
fn a_naive_timestamp_without_a_zone_is_flagged() {
    let mut normalizer = TimestampNormalizer::new(None, None);

    assert_eq!(
        normalizer.normalize(naive(Some(2026), (12, 17), (10, 0, 0))),
        Err(NormalizationError::NoTimeZone)
    );
}
