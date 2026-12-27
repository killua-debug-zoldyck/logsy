//! Count, min, max, sum and mean are exact against reference values
//! computed independently in the test.

use logsy_analytics::{AggregationLimits, MetricValue};

use crate::support::{Lcg, aggregate, buckets, sample};

#[test]
fn integer_statistics_match_an_exact_reference() {
    let limits = AggregationLimits::default();
    let mut random = Lcg(7);
    let values: Vec<i64> = (0..10_000)
        .map(|_| (random.next_unit() * 2_000_001.0) as i64 - 1_000_000)
        .collect();
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| sample(index as i64 * 7, MetricValue::Integer(*value), index as u64))
        .collect();
    let series = aggregate(buckets(70_000, 10_000, &limits), &limits, &samples);

    for (index, bucket) in series.buckets().iter().enumerate() {
        let start = index as i64 * 10_000;
        let in_bucket: Vec<i64> = values
            .iter()
            .enumerate()
            .filter(|(at, _)| (start..start + 10_000).contains(&(*at as i64 * 7)))
            .map(|(_, value)| *value)
            .collect();
        let stats = bucket.stats();
        assert_eq!(stats.count(), in_bucket.len() as u64, "bucket {index}");
        let min = *in_bucket.iter().min().expect("values");
        let max = *in_bucket.iter().max().expect("values");
        assert_eq!(
            stats.min().map(|m| m.value),
            Some(MetricValue::Integer(min))
        );
        assert_eq!(
            stats.max().map(|m| m.value),
            Some(MetricValue::Integer(max))
        );
        let sum: i128 = in_bucket.iter().map(|value| i128::from(*value)).sum();
        assert_eq!(stats.sum(), Some(sum as f64), "bucket {index}");
        // |sum| < 2^53, so the quotient is the correctly rounded mean.
        assert_eq!(
            stats.mean(),
            Some(sum as f64 / in_bucket.len() as f64),
            "bucket {index}"
        );
    }
}

#[test]
fn sums_beyond_64_bits_stay_exact() {
    let limits = AggregationLimits::default();
    let values = [i64::MAX, i64::MAX, i64::MIN, 3, i64::MAX];
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| sample(index as i64, MetricValue::Integer(*value), index as u64))
        .collect();
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &samples);
    let stats = series.buckets()[0].stats();
    let sum: i128 = values.iter().map(|value| i128::from(*value)).sum();
    assert_eq!(stats.sum(), Some(sum as f64));
    assert_eq!(stats.mean(), Some(sum as f64 / 5.0));
    assert_eq!(
        stats.min().map(|m| m.value),
        Some(MetricValue::Integer(i64::MIN))
    );
    assert_eq!(
        stats.max().map(|m| m.value),
        Some(MetricValue::Integer(i64::MAX))
    );
}

#[test]
fn float_sums_do_not_lose_small_terms() {
    let limits = AggregationLimits::default();
    // Naive left-to-right summation gives 0 (1e16 + 1 rounds to 1e16).
    let values = [1e16, 1.0, -1e16, 1.0];
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| sample(index as i64, MetricValue::Float(*value), index as u64))
        .collect();
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &samples);
    let stats = series.buckets()[0].stats();
    assert_eq!(stats.sum(), Some(2.0));
    assert_eq!(stats.mean(), Some(0.5));
}

#[test]
fn mixed_integer_and_float_extremes_compare_exactly() {
    let limits = AggregationLimits::default();
    // 2^53 + 1 is not a float; as a float it would tie with 2^53.
    let big = (1i64 << 53) + 1;
    let values = [
        MetricValue::Float(9_007_199_254_740_992.0),
        MetricValue::Integer(big),
        MetricValue::Float(-0.5),
        MetricValue::Integer(0),
    ];
    let samples: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, value)| sample(index as i64, *value, index as u64))
        .collect();
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &samples);
    let stats = series.buckets()[0].stats();
    assert_eq!(
        stats.max().map(|m| m.value),
        Some(MetricValue::Integer(big))
    );
    assert_eq!(stats.min().map(|m| m.value), Some(MetricValue::Float(-0.5)));
}

#[test]
fn extremes_keep_the_first_sample_that_reached_them_with_its_links() {
    let limits = AggregationLimits::default();
    let samples = [
        sample(10, MetricValue::Integer(5), 0),
        sample(20, MetricValue::Integer(9), 1),
        sample(30, MetricValue::Integer(9), 2),
        sample(40, MetricValue::Integer(1), 3),
        sample(50, MetricValue::Integer(1), 4),
    ];
    let series = aggregate(buckets(1000, 1000, &limits), &limits, &samples);
    let stats = series.buckets()[0].stats();
    let max = stats.max().expect("max");
    assert_eq!(max.event, samples[1].event);
    assert_eq!(max.value_span, samples[1].value_span);
    assert_eq!(max.at, samples[1].timestamp.instant());
    let min = stats.min().expect("min");
    assert_eq!(min.event, samples[3].event);
}
