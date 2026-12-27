//! Heatmaps: exact counts per time bucket and value bin.

use logsy_analytics::{
    AggregationError, AggregationLimits, DistributionLimits, MetricValue, ValueHeatmap,
};

use crate::support::{Lcg, bins, buckets, must, sample};

#[test]
fn cells_match_a_reference_and_totals_are_exact() {
    let limits = AggregationLimits::default();
    let time = buckets(10_000, 1_000, &limits);
    let values = bins(0.0, 50.0, 5);
    let mut heatmap = must(
        ValueHeatmap::new(time, values, &DistributionLimits::default()),
        "heatmap",
    );
    let mut random = Lcg(9);
    let mut expected = vec![[0u64; 5]; 10];
    let mut expected_below = [0u64; 10];
    let mut expected_above = [0u64; 10];
    let mut outside = 0u64;
    for index in 0..5_000u64 {
        let at = (random.next_unit() * 11_000.0) as i64 - 500;
        let value = random.next_unit() * 60.0 - 5.0;
        heatmap.add(&sample(at, MetricValue::Float(value), index));
        if !(0..10_000).contains(&at) {
            outside += 1;
            continue;
        }
        let row = (at / 1_000) as usize;
        if value < 0.0 {
            expected_below[row] += 1;
        } else if value >= 50.0 {
            expected_above[row] += 1;
        } else {
            expected[row][(value / 10.0) as usize] += 1;
        }
    }

    assert_eq!(heatmap.time_buckets().len(), 10);
    assert_eq!(heatmap.value_bins().len(), 5);
    for (row, expected_row) in expected.iter().enumerate() {
        for (column, expected_count) in expected_row.iter().enumerate() {
            assert_eq!(
                heatmap.count(row, column),
                Some(*expected_count),
                "({row}, {column})"
            );
        }
        assert_eq!(heatmap.below(row), Some(expected_below[row]));
        assert_eq!(heatmap.above(row), Some(expected_above[row]));
    }
    assert_eq!(heatmap.count(10, 0), None);
    assert_eq!(heatmap.count(0, 5), None);
    assert_eq!(heatmap.outside_time_range(), outside);
    assert_eq!(heatmap.total(), 5_000);
    let in_cells: u64 = (0..10)
        .map(|row| {
            (0..5)
                .map(|column| heatmap.count(row, column).unwrap_or(0))
                .sum::<u64>()
                + heatmap.below(row).unwrap_or(0)
                + heatmap.above(row).unwrap_or(0)
        })
        .sum();
    assert_eq!(in_cells + heatmap.outside_time_range(), heatmap.total());
}

#[test]
fn too_many_cells_are_refused() {
    let limits = AggregationLimits::default();
    let small = must(DistributionLimits::new(1_000, 49, 10, 10), "limits");
    let refused = ValueHeatmap::new(buckets(10_000, 1_000, &limits), bins(0.0, 1.0, 5), &small)
        .expect_err("50 cells");
    assert!(
        matches!(
            refused,
            AggregationError::TooManyCells {
                needed: 50,
                limit: 49
            }
        ),
        "{refused:?}"
    );
    assert!(refused.to_string().contains("fewer"), "{refused}");
}
