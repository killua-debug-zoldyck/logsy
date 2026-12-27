//! Validated, provisional limits and bucket definitions.

use std::time::Duration;

use logsy_analytics::{
    AggregationError, AggregationLimits, DEFAULT_MAX_BUCKETS, DEFAULT_MAX_SKETCH_BINS,
    DEFAULT_RELATIVE_ACCURACY, MAX_BUCKET_WIDTH, MAX_BUCKETS_CEILING, MAX_RELATIVE_ACCURACY,
    MAX_SKETCH_BINS_CEILING, MIN_BUCKET_WIDTH, MIN_RELATIVE_ACCURACY, MIN_SKETCH_BINS, Quantile,
    TimeBuckets,
};

use crate::support::at_ms;

#[test]
fn the_defaults_are_the_documented_provisional_values() {
    let limits = AggregationLimits::default();
    assert_eq!(limits.max_buckets(), DEFAULT_MAX_BUCKETS);
    assert_eq!(limits.relative_accuracy(), DEFAULT_RELATIVE_ACCURACY);
    assert_eq!(limits.max_sketch_bins(), DEFAULT_MAX_SKETCH_BINS);
    assert_eq!(DEFAULT_MAX_BUCKETS, 4_096);
    assert_eq!(DEFAULT_RELATIVE_ACCURACY, 0.01);
    assert_eq!(DEFAULT_MAX_SKETCH_BINS, 1_024);
    assert_eq!(MIN_BUCKET_WIDTH, Duration::from_millis(1));
    assert_eq!(MAX_BUCKET_WIDTH, Duration::from_secs(366 * 86_400));
}

#[test]
fn limits_are_validated_against_their_ranges() {
    let ok = |buckets, accuracy, bins| AggregationLimits::new(buckets, accuracy, bins).is_ok();
    assert!(ok(1, MIN_RELATIVE_ACCURACY, MIN_SKETCH_BINS));
    assert!(ok(
        MAX_BUCKETS_CEILING,
        MAX_RELATIVE_ACCURACY,
        MAX_SKETCH_BINS_CEILING
    ));
    assert!(!ok(0, 0.01, 512));
    assert!(!ok(MAX_BUCKETS_CEILING + 1, 0.01, 512));
    assert!(!ok(100, MIN_RELATIVE_ACCURACY / 2.0, 512));
    assert!(!ok(100, MAX_RELATIVE_ACCURACY * 2.0, 512));
    assert!(!ok(100, f64::NAN, 512));
    assert!(!ok(100, 0.01, MIN_SKETCH_BINS - 1));
    assert!(!ok(100, 0.01, MAX_SKETCH_BINS_CEILING + 1));
    let error = AggregationLimits::new(0, 0.01, 512).expect_err("zero buckets");
    assert!(
        matches!(error, AggregationError::InvalidLimit { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("bucket"), "{error}");
}

#[test]
fn bucket_definitions_are_validated() {
    let limits = AggregationLimits::default();
    let new = |end_ms, width: Duration| TimeBuckets::new(at_ms(0), at_ms(end_ms), width, &limits);
    assert!(matches!(
        new(0, Duration::from_secs(1)),
        Err(AggregationError::EmptyRange)
    ));
    assert!(matches!(
        new(-5, Duration::from_secs(1)),
        Err(AggregationError::EmptyRange)
    ));
    assert!(matches!(
        new(1000, Duration::from_micros(999)),
        Err(AggregationError::WidthOutOfRange { .. })
    ));
    assert!(matches!(
        new(1000, MAX_BUCKET_WIDTH + Duration::from_millis(1)),
        Err(AggregationError::WidthOutOfRange { .. })
    ));
    // 4,097 buckets of 1 ms are one too many by default.
    let too_many = new(4_097, Duration::from_millis(1)).expect_err("too many");
    assert!(
        matches!(
            too_many,
            AggregationError::TooManyBuckets {
                needed: 4_097,
                limit: 4_096
            }
        ),
        "{too_many:?}"
    );
    assert!(too_many.to_string().contains("wider"), "{too_many}");
    assert_eq!(
        new(4_096, Duration::from_millis(1))
            .expect("exactly the limit")
            .len(),
        4_096
    );
}

#[test]
fn quantiles_must_lie_between_zero_and_one() {
    assert!(Quantile::new(0.0).is_ok());
    assert!(Quantile::new(1.0).is_ok());
    assert!(Quantile::new(0.5).is_ok());
    assert!(Quantile::new(-0.01).is_err());
    assert!(Quantile::new(1.01).is_err());
    assert!(Quantile::new(f64::NAN).is_err());
}
