//! Histograms: exact counts per value bin, with every value accounted for.

use logsy_analytics::{MetricValue, ValueHistogram};

use crate::support::{Lcg, bins, sample};

#[test]
fn counts_match_a_reference_and_totals_are_exact() {
    let bins = bins(0.0, 100.0, 20);
    let mut histogram = ValueHistogram::new(bins);
    let mut random = Lcg(5);
    let values: Vec<f64> = (0..10_000)
        .map(|_| random.next_unit() * 120.0 - 10.0)
        .collect();
    for (index, value) in values.iter().enumerate() {
        histogram.add(&sample(
            index as i64,
            MetricValue::Float(*value),
            index as u64,
        ));
    }

    let mut expected = [0u64; 20];
    let (mut below, mut above) = (0u64, 0u64);
    for value in &values {
        if *value < 0.0 {
            below += 1;
        } else if *value >= 100.0 {
            above += 1;
        } else {
            // Edges are 5.0 × i, exact in binary for these bins.
            expected[(*value / 5.0) as usize] += 1;
        }
    }
    assert_eq!(histogram.counts(), &expected);
    assert_eq!(histogram.below(), below);
    assert_eq!(histogram.above(), above);
    assert_eq!(histogram.total(), 10_000);
    assert_eq!(
        histogram.counts().iter().sum::<u64>() + histogram.below() + histogram.above(),
        histogram.total()
    );
}

#[test]
fn an_empty_histogram_has_zero_counts() {
    let histogram = ValueHistogram::new(bins(0.0, 1.0, 4));
    assert_eq!(histogram.counts(), &[0, 0, 0, 0]);
    assert_eq!(histogram.total(), 0);
}
