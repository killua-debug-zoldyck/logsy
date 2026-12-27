//! Date rollover: year-less timestamps move into the next year at the turn
//! of the year, and local dates roll over when converted to UTC.

use logsy_parser::{NormalizationError, TimestampNormalizer};

use crate::support::{naive, utc, zone};

#[test]
fn year_less_timestamps_roll_into_the_next_year() {
    let utc_zone = zone("UTC");
    let mut normalizer = TimestampNormalizer::new(Some(&utc_zone), Some(2026));

    let december = normalizer
        .normalize(naive(None, (12, 31), (23, 59, 59)))
        .expect("dec");
    let january = normalizer
        .normalize(naive(None, (1, 1), (0, 0, 1)))
        .expect("jan");
    let february = normalizer
        .normalize(naive(None, (2, 1), (0, 0, 0)))
        .expect("feb");

    assert_eq!(december.instant(), utc(2026, (12, 31), (23, 59, 59)));
    assert_eq!(december.inferred_year(), Some(2026));
    assert_eq!(january.instant(), utc(2027, (1, 1), (0, 0, 1)));
    assert_eq!(january.inferred_year(), Some(2027));
    assert_eq!(february.inferred_year(), Some(2027));
}

#[test]
fn a_late_december_event_after_the_rollover_stays_in_the_old_year() {
    let utc_zone = zone("UTC");
    let mut normalizer = TimestampNormalizer::new(Some(&utc_zone), Some(2026));

    normalizer
        .normalize(naive(None, (12, 31), (23, 59, 59)))
        .expect("dec");
    normalizer
        .normalize(naive(None, (1, 1), (0, 0, 1)))
        .expect("jan");
    let late = normalizer
        .normalize(naive(None, (12, 31), (23, 59, 58)))
        .expect("late");
    let next = normalizer
        .normalize(naive(None, (1, 1), (0, 0, 2)))
        .expect("next");

    assert_eq!(late.inferred_year(), Some(2026));
    assert_eq!(next.inferred_year(), Some(2027));
}

#[test]
fn a_leap_day_without_year_needs_a_leap_year() {
    let utc_zone = zone("UTC");
    let mut normalizer = TimestampNormalizer::new(Some(&utc_zone), Some(2026));

    assert_eq!(
        normalizer.normalize(naive(None, (2, 29), (0, 0, 0))),
        Err(NormalizationError::NoSuchDate {
            year: 2026,
            month: 2,
            day: 29
        })
    );
    let mut leap = TimestampNormalizer::new(Some(&utc_zone), Some(2028));
    let normalized = leap
        .normalize(naive(None, (2, 29), (0, 0, 0)))
        .expect("leap day");
    assert_eq!(normalized.instant(), utc(2028, (2, 29), (0, 0, 0)));
}

#[test]
fn a_year_less_timestamp_without_a_reference_year_is_flagged() {
    let utc_zone = zone("UTC");
    let mut normalizer = TimestampNormalizer::new(Some(&utc_zone), None);

    assert_eq!(
        normalizer.normalize(naive(None, (12, 17), (10, 0, 0))),
        Err(NormalizationError::NoReferenceYear)
    );
}

#[test]
fn local_new_year_rolls_over_in_utc() {
    let toronto = zone("America/Toronto");
    let mut normalizer = TimestampNormalizer::new(Some(&toronto), None);

    let normalized = normalizer
        .normalize(naive(Some(2026), (12, 31), (22, 0, 0)))
        .expect("normalized");

    assert_eq!(normalized.instant(), utc(2027, (1, 1), (3, 0, 0)));
}
