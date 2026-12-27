//! Sketch quantiles stay within their documented relative error bound of
//! the exact quantile, computed here by sorting.

use logsy_analytics::{AggregationLimits, MetricValue, QUANTILE_METHOD, Quantile, QuantileLabel};

use crate::support::{Lcg, aggregate, buckets, must, sample};

/// The exact q-quantile: the element of rank ⌊q·(n−1)⌋ of the sorted
/// values, as the sketch defines it.
fn exact(sorted: &[f64], q: f64) -> f64 {
    sorted[(q * (sorted.len() - 1) as f64).floor() as usize]
}

const QS: [f64; 9] = [0.0, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1.0];

fn check_bound(values: &[f64], limits: &AggregationLimits, name: &str) {
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            sample(
                index as i64 % 1000,
                MetricValue::Float(*value),
                index as u64,
            )
        })
        .collect();
    let series = aggregate(buckets(1000, 1000, limits), limits, &samples);
    let bucket = &series.buckets()[0];
    let label = bucket.quantile_label();
    assert!(!label.lowest_collapsed, "{name}: {label:?}");
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let alpha = limits.relative_accuracy();
    for q in QS {
        let estimate = must(
            bucket
                .quantile(must(Quantile::new(q), "q"))
                .ok_or("empty bucket"),
            "estimate",
        );
        let truth = exact(&sorted, q);
        // Floating-point rounding in the logarithm adds far less than
        // 1e-9 of the bound.
        let bound = alpha * truth.abs() * (1.0 + 1e-9);
        assert!(
            (estimate - truth).abs() <= bound,
            "{name} q={q}: estimate {estimate}, exact {truth}, bound {bound}"
        );
    }
}

#[test]
fn uniform_values_are_within_the_bound() {
    let limits = AggregationLimits::default();
    let mut random = Lcg(1);
    let values: Vec<f64> = (0..20_000)
        .map(|_| 1.0 + random.next_unit() * 999.0)
        .collect();
    check_bound(&values, &limits, "uniform");
}

#[test]
fn heavy_tailed_values_are_within_the_bound() {
    let limits = AggregationLimits::default();
    let mut random = Lcg(2);
    // Exponential latencies around 50 ms, spanning several decades.
    let values: Vec<f64> = (0..20_000)
        .map(|_| -50.0 * (1.0 - random.next_unit()).ln() + 0.001)
        .collect();
    check_bound(&values, &limits, "exponential");
}

#[test]
fn negative_zero_and_positive_values_are_within_the_bound() {
    let limits = AggregationLimits::default();
    let mut random = Lcg(3);
    let values: Vec<f64> = (0..10_000)
        .map(|index| match index % 5 {
            0 => 0.0,
            1 | 2 => -(1.0 + random.next_unit() * 100.0),
            _ => 1.0 + random.next_unit() * 100.0,
        })
        .collect();
    check_bound(&values, &limits, "signed");
}

#[test]
fn a_finer_accuracy_gives_a_tighter_bound() {
    let limits = must(AggregationLimits::new(100, 0.001, 8192), "limits");
    let mut random = Lcg(4);
    let values: Vec<f64> = (0..20_000)
        .map(|_| 1.0 + random.next_unit() * 9.0)
        .collect();
    check_bound(&values, &limits, "fine");
}

#[test]
fn integer_values_are_within_the_bound() {
    let limits = AggregationLimits::default();
    let samples: Vec<_> = (1..=1000)
        .map(|value| sample(value, MetricValue::Integer(value), value as u64))
        .collect();
    let series = aggregate(buckets(2000, 2000, &limits), &limits, &samples);
    let bucket = &series.buckets()[0];
    let median = bucket
        .quantile(must(Quantile::new(0.5), "q"))
        .expect("non-empty");
    // Rank ⌊0.5·999⌋ = 499 is the value 500.
    assert!((median - 500.0).abs() <= 5.0, "{median}");
}

#[test]
fn an_empty_bucket_has_no_quantiles() {
    let limits = AggregationLimits::default();
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &[]);
    assert_eq!(
        series.buckets()[0].quantile(must(Quantile::new(0.5), "q")),
        None
    );
}

#[test]
fn too_wide_a_range_for_the_bins_collapses_the_lowest_values_and_says_so() {
    let limits = must(AggregationLimits::new(100, 0.01, 16), "limits");
    // 16 bins at 1% cover about a factor 1.4; these values span 10^6.
    let values = [1.0, 10.0, 100.0, 1_000.0, 10_000.0, 100_000.0, 1_000_000.0];
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| sample(index as i64, MetricValue::Float(*value), index as u64))
        .collect();
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &samples);
    let bucket = &series.buckets()[0];
    assert!(bucket.quantile_label().lowest_collapsed);
    // The highest values keep the bound.
    let top = bucket
        .quantile(must(Quantile::new(1.0), "q"))
        .expect("non-empty");
    assert!((top - 1_000_000.0).abs() <= 0.01 * 1_000_000.0 * (1.0 + 1e-9));
    // Exact statistics are unaffected by the sketch.
    assert_eq!(
        bucket.stats().min().map(|m| m.value),
        Some(MetricValue::Float(1.0))
    );
}

#[test]
fn the_label_states_the_method_and_its_bound() {
    let limits = AggregationLimits::default();
    let series = aggregate(
        buckets(1000, 1000, &limits),
        &limits,
        &[sample(0, MetricValue::Integer(3), 0)],
    );
    let label: QuantileLabel = series.buckets()[0].quantile_label();
    assert_eq!(label.method, QUANTILE_METHOD);
    assert_eq!(QUANTILE_METHOD, "DDSketch");
    assert_eq!(label.relative_accuracy, 0.01);
    assert!(!label.lowest_collapsed);
    assert_eq!(
        label.to_string(),
        "DDSketch estimate, within ±1% of the exact value"
    );
}
