//! Value bin definitions and their validated, provisional limits.

use logsy_analytics::{
    AggregationError, BinPlacement, DEFAULT_MAX_DISTINCT_VALUES, DEFAULT_MAX_HEATMAP_CELLS,
    DEFAULT_MAX_HISTOGRAM_BINS, DEFAULT_MAX_VALUE_LEN, DistributionLimits,
    MAX_DISTINCT_VALUES_CEILING, MAX_HEATMAP_CELLS_CEILING, MAX_HISTOGRAM_BINS_CEILING,
    MAX_VALUE_LEN_CEILING, MetricValue, ValueBins,
};

use crate::support::bins;

#[test]
fn the_defaults_are_the_documented_provisional_values() {
    let limits = DistributionLimits::default();
    assert_eq!(limits.max_histogram_bins(), DEFAULT_MAX_HISTOGRAM_BINS);
    assert_eq!(limits.max_heatmap_cells(), DEFAULT_MAX_HEATMAP_CELLS);
    assert_eq!(limits.max_distinct_values(), DEFAULT_MAX_DISTINCT_VALUES);
    assert_eq!(limits.max_value_len(), DEFAULT_MAX_VALUE_LEN);
    assert_eq!(
        (
            DEFAULT_MAX_HISTOGRAM_BINS,
            DEFAULT_MAX_HEATMAP_CELLS,
            DEFAULT_MAX_DISTINCT_VALUES,
            DEFAULT_MAX_VALUE_LEN
        ),
        (1_000, 1_048_576, 10_000, 1_024)
    );
}

#[test]
fn limits_are_validated_against_their_ranges() {
    let new = DistributionLimits::new;
    assert!(new(1, 1, 1, 1).is_ok());
    assert!(
        new(
            MAX_HISTOGRAM_BINS_CEILING,
            MAX_HEATMAP_CELLS_CEILING,
            MAX_DISTINCT_VALUES_CEILING,
            MAX_VALUE_LEN_CEILING
        )
        .is_ok()
    );
    assert!(new(0, 1, 1, 1).is_err());
    assert!(new(MAX_HISTOGRAM_BINS_CEILING + 1, 1, 1, 1).is_err());
    assert!(new(1, 0, 1, 1).is_err());
    assert!(new(1, MAX_HEATMAP_CELLS_CEILING + 1, 1, 1).is_err());
    assert!(new(1, 1, 0, 1).is_err());
    assert!(new(1, 1, MAX_DISTINCT_VALUES_CEILING + 1, 1).is_err());
    assert!(new(1, 1, 1, 0).is_err());
    assert!(new(1, 1, 1, MAX_VALUE_LEN_CEILING + 1).is_err());
}

#[test]
fn bins_are_validated() {
    let limits = DistributionLimits::default();
    let new = |lower, upper, count| ValueBins::new(lower, upper, count, &limits);
    assert!(matches!(
        new(1.0, 1.0, 10),
        Err(AggregationError::EmptyValueRange)
    ));
    assert!(matches!(
        new(2.0, 1.0, 10),
        Err(AggregationError::EmptyValueRange)
    ));
    assert!(matches!(
        new(f64::NAN, 1.0, 10),
        Err(AggregationError::EmptyValueRange)
    ));
    assert!(matches!(
        new(0.0, f64::INFINITY, 10),
        Err(AggregationError::EmptyValueRange)
    ));
    assert!(matches!(
        new(0.0, 1.0, 0),
        Err(AggregationError::InvalidLimit { .. })
    ));
    assert!(matches!(
        new(0.0, 1.0, DEFAULT_MAX_HISTOGRAM_BINS + 1),
        Err(AggregationError::InvalidLimit { .. })
    ));
    // Bins too narrow to tell their edges apart.
    assert!(matches!(
        new(1.0, 1.0 + f64::EPSILON, 10),
        Err(AggregationError::EmptyValueRange)
    ));
}

#[test]
fn bins_are_half_open_and_the_last_ends_at_the_upper_bound() {
    let bins = bins(0.0, 1.0, 10);
    assert_eq!(bins.len(), 10);
    assert_eq!(bins.range(0), Some((0.0, 0.1)));
    assert_eq!(bins.range(9).map(|(_, upper)| upper), Some(1.0));
    assert_eq!(bins.range(10), None);
    // Every edge is the lower bound of the next bin.
    for index in 0..9 {
        assert_eq!(
            bins.range(index).map(|(_, upper)| upper),
            bins.range(index + 1).map(|(lower, _)| lower)
        );
    }
    let place = |value| bins.place(value);
    assert_eq!(place(MetricValue::Float(-0.000_1)), BinPlacement::Below);
    assert_eq!(place(MetricValue::Float(0.0)), BinPlacement::Bin(0));
    assert_eq!(place(MetricValue::Integer(0)), BinPlacement::Bin(0));
    assert_eq!(place(MetricValue::Float(0.1)), BinPlacement::Bin(1));
    assert_eq!(place(MetricValue::Float(0.999_999)), BinPlacement::Bin(9));
    assert_eq!(place(MetricValue::Float(1.0)), BinPlacement::Above);
    assert_eq!(place(MetricValue::Integer(1)), BinPlacement::Above);
}

#[test]
fn every_value_lands_in_the_bin_whose_edges_contain_it() {
    let bins = bins(-3.7, 11.3, 37);
    let mut value = -5.0;
    while value < 13.0 {
        match bins.place(MetricValue::Float(value)) {
            BinPlacement::Bin(index) => {
                let (lower, upper) = bins.range(index).expect("bin");
                assert!(lower <= value && value < upper, "{value} in {index}");
            }
            BinPlacement::Below => assert!(value < -3.7),
            BinPlacement::Above => assert!(value >= 11.3),
        }
        value += 0.013;
    }
}

#[test]
fn integers_beyond_float_precision_are_placed_exactly() {
    // The edge is 2^54. As a float, 2^54 − 1 rounds up onto the edge, which
    // would put it in the upper bin; compared exactly it is below.
    let edge = 18_014_398_509_481_984.0;
    let bins = bins(0.0, edge * 2.0, 2);
    assert_eq!(
        bins.place(MetricValue::Integer((1 << 54) - 1)),
        BinPlacement::Bin(0)
    );
    assert_eq!(
        bins.place(MetricValue::Integer(1 << 54)),
        BinPlacement::Bin(1)
    );
    assert_eq!(
        bins.place(MetricValue::Integer((1 << 55) - 1)),
        BinPlacement::Bin(1)
    );
    assert_eq!(
        bins.place(MetricValue::Integer(1 << 55)),
        BinPlacement::Above
    );
    assert_eq!(
        bins.place(MetricValue::Integer(i64::MAX)),
        BinPlacement::Above
    );
    assert_eq!(
        bins.place(MetricValue::Integer(i64::MIN)),
        BinPlacement::Below
    );
}
