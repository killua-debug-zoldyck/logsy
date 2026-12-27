//! Downsampling keeps each bucket's extremes, as the very samples they came
//! from, and statistics come from the full data.

use logsy_analytics::{
    AggregationLimits, ExtremaDownsampler, MetricSample, MetricValue, downsample_extrema,
};

use crate::support::{Lcg, aggregate, buckets, sample};

fn series(count: usize, seed: u64) -> Vec<MetricSample> {
    let mut random = Lcg(seed);
    (0..count)
        .map(|index| {
            let value = (random.next_unit() * 1_000_000.0) as i64;
            // Times out of order across the whole range.
            let at = (random.next_unit() * 100_000.0) as i64;
            sample(at, MetricValue::Integer(value), index as u64)
        })
        .collect()
}

#[test]
fn every_bucket_keeps_its_minimum_and_maximum_samples() {
    let limits = AggregationLimits::default();
    let samples = series(50_000, 1);
    let buckets = buckets(100_000, 250, &limits);
    let reduced = downsample_extrema(&samples, buckets);
    let full = aggregate(buckets, &limits, &samples);

    assert_eq!(reduced.input_count(), 50_000);
    assert!(reduced.points().len() <= 2 * buckets.len());
    for (index, bucket) in full.buckets().iter().enumerate() {
        let (start, end) = buckets.range(index).expect("bucket");
        let points: Vec<_> = reduced
            .points()
            .iter()
            .filter(|point| (start..end).contains(&point.timestamp.instant()))
            .collect();
        let (min, max) = (bucket.stats().min(), bucket.stats().max());
        match (min, max) {
            (Some(min), Some(max)) => {
                assert!(
                    points.iter().any(|point| point.event == min.event),
                    "bucket {index}: minimum missing"
                );
                assert!(
                    points.iter().any(|point| point.event == max.event),
                    "bucket {index}: maximum missing"
                );
                assert_eq!(points.len(), if min.event == max.event { 1 } else { 2 });
            }
            _ => assert!(points.is_empty(), "bucket {index}"),
        }
    }
}

#[test]
fn points_are_input_samples_in_time_order() {
    let limits = AggregationLimits::default();
    let samples = series(5_000, 2);
    let reduced = downsample_extrema(&samples, buckets(100_000, 1000, &limits));
    for point in reduced.points() {
        assert!(samples.contains(point), "{point:?} is not an input sample");
    }
    assert!(
        reduced
            .points()
            .windows(2)
            .all(|pair| pair[0].timestamp.instant() <= pair[1].timestamp.instant())
    );
}

#[test]
fn a_single_spike_survives_any_reduction() {
    let limits = AggregationLimits::default();
    let mut samples: Vec<_> = (0..10_000)
        .map(|index| sample(index * 10, MetricValue::Float(1.0), index as u64))
        .collect();
    samples[7_777] = sample(77_770, MetricValue::Float(1e9), 7_777);
    let reduced = downsample_extrema(&samples, buckets(100_000, 50_000, &limits));
    assert!(
        reduced
            .points()
            .iter()
            .any(|point| point.value == MetricValue::Float(1e9))
    );
    assert!(reduced.points().len() <= 4);
}

#[test]
fn raw_statistics_come_from_the_full_data_unaffected() {
    let limits = AggregationLimits::default();
    let samples = series(20_000, 3);
    let buckets = buckets(100_000, 5_000, &limits);
    let before = aggregate(buckets, &limits, &samples);
    let reduced = downsample_extrema(&samples, buckets);
    let after = aggregate(buckets, &limits, &samples);
    let of_points = aggregate(buckets, &limits, reduced.points());
    for ((before, after), points) in before
        .buckets()
        .iter()
        .zip(after.buckets())
        .zip(of_points.buckets())
    {
        // Downsampling borrows the samples: the full statistics are the same.
        assert_eq!(before.stats(), after.stats());
        // The points keep the extremes but not the count or the mean, which
        // is why statistics are never computed from them.
        assert_eq!(before.stats().min(), points.stats().min());
        assert_eq!(before.stats().max(), points.stats().max());
        assert!(points.stats().count() <= 2);
        assert!(before.stats().count() > points.stats().count());
    }
}

#[test]
fn samples_outside_the_range_are_counted() {
    let limits = AggregationLimits::default();
    let samples = [
        sample(-1, MetricValue::Integer(1), 0),
        sample(10, MetricValue::Integer(2), 1),
        sample(1000, MetricValue::Integer(3), 2),
    ];
    let reduced = downsample_extrema(samples, buckets(1000, 100, &limits));
    assert_eq!(reduced.outside_range(), 2);
    assert_eq!(reduced.points().len(), 1);
    assert_eq!(reduced.input_count(), 3);
}

#[test]
fn a_streamed_series_is_reduced_without_being_collected() {
    let limits = AggregationLimits::default();
    // One million samples generated on the fly: only the points are kept.
    let stream = (0..1_000_000i64).map(|index| {
        sample(
            index % 100_000,
            MetricValue::Integer((index * 7919) % 1_000_003),
            index as u64,
        )
    });
    let reduced = downsample_extrema(stream, buckets(100_000, 100, &limits));
    assert_eq!(reduced.input_count(), 1_000_000);
    assert!(reduced.points().len() <= 2_000);
}

#[test]
fn ties_keep_the_first_sample_as_the_aggregation_does() {
    let limits = AggregationLimits::default();
    let samples = [
        sample(10, MetricValue::Integer(4), 0),
        sample(20, MetricValue::Integer(4), 1),
        sample(30, MetricValue::Integer(4), 2),
    ];
    let reduced = downsample_extrema(samples, buckets(1000, 1000, &limits));
    assert_eq!(reduced.points(), &samples[..1]);
}

#[test]
fn samples_added_one_at_a_time_are_reduced_as_a_series_is() {
    let limits = AggregationLimits::default();
    let mut samples = series(5_000, 4);
    samples.push(sample(-5, MetricValue::Integer(9), 9_999));
    let buckets = buckets(100_000, 2_500, &limits);
    let mut downsampler = ExtremaDownsampler::new(buckets);
    for one in &samples {
        downsampler.add(one);
    }
    assert_eq!(downsampler.finish(), downsample_extrema(&samples, buckets));
}
