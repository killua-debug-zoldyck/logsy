//! Bucket boundaries: half-open, aligned to the range start, the last one
//! cut at the range end; samples outside are counted, not dropped silently.

use logsy_analytics::{AggregationLimits, MetricValue};

use crate::support::{aggregate, at_ms, buckets, sample};

#[test]
fn buckets_are_half_open_and_the_last_is_cut_at_the_end() {
    let limits = AggregationLimits::default();
    let buckets = buckets(2500, 1000, &limits);
    assert_eq!(buckets.len(), 3);
    let ranges: Vec<_> = (0..buckets.len())
        .map(|index| buckets.range(index).expect("bucket"))
        .collect();
    assert_eq!(
        ranges,
        vec![
            (at_ms(0), at_ms(1000)),
            (at_ms(1000), at_ms(2000)),
            (at_ms(2000), at_ms(2500)),
        ]
    );
    assert_eq!(buckets.range(3), None);
}

#[test]
fn samples_go_to_the_bucket_containing_their_time() {
    let limits = AggregationLimits::default();
    let value = MetricValue::Integer(1);
    let series = aggregate(
        buckets(2500, 1000, &limits),
        &limits,
        &[
            sample(-1, value, 0),   // before the start
            sample(0, value, 1),    // first instant of bucket 0
            sample(999, value, 2),  // last millisecond of bucket 0
            sample(1000, value, 3), // first instant of bucket 1
            sample(2499, value, 4),
            sample(2500, value, 5), // the end is excluded
        ],
    );
    let counts: Vec<_> = series
        .buckets()
        .iter()
        .map(|bucket| bucket.stats().count())
        .collect();
    assert_eq!(counts, vec![2, 1, 1]);
    assert_eq!(series.outside_range(), 2);
    assert_eq!(series.total_count(), 4);
}

#[test]
fn every_bucket_is_reported_even_when_empty() {
    let limits = AggregationLimits::default();
    let series = aggregate(
        buckets(5000, 1000, &limits),
        &limits,
        &[sample(4200, MetricValue::Float(2.5), 0)],
    );
    assert_eq!(series.buckets().len(), 5);
    for bucket in &series.buckets()[..4] {
        assert_eq!(bucket.stats().count(), 0);
        assert_eq!(bucket.stats().min(), None);
        assert_eq!(bucket.stats().mean(), None);
    }
    assert_eq!(series.buckets()[4].start(), at_ms(4000));
    assert_eq!(series.buckets()[4].end(), at_ms(5000));
}
