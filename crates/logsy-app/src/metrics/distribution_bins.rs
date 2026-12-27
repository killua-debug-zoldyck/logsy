//! The value bins of a series' histogram: about [`BINS`] of equal width
//! with round edges, from at or below its lowest value to above its
//! highest, so that every value read is in a bin. Integers that take no
//! more than [`BINS`] values have a bin each.

use logsy_analytics::{BinPlacement, BucketSeries, DistributionLimits, MetricValue, ValueBins};

use super::as_float;
use crate::number_ticks;

/// About how many bins a histogram has: enough to show a shape, few enough
/// that each bar is wide and its label readable. **Provisional**; the edges
/// are round, so a histogram has from half of it to one more.
pub(crate) const BINS: usize = 20;

/// The bins of the values of `series` in its time range.
///
/// # Errors
///
/// Returns why in words: it has no values, or they cannot be divided.
pub(crate) fn bins_of(series: &BucketSeries) -> Result<ValueBins, String> {
    let stats = series.buckets().iter().map(|bucket| bucket.stats());
    let lowest = stats
        .clone()
        .filter_map(|stats| stats.min())
        .map(|one| one.value);
    let highest = stats.filter_map(|stats| stats.max()).map(|one| one.value);
    let by_float = |a: &MetricValue, b: &MetricValue| as_float(*a).total_cmp(&as_float(*b));
    match (lowest.min_by(by_float), highest.max_by(by_float)) {
        (Some(lowest), Some(highest)) => bins_around(lowest, highest),
        _ => Err("it has no values in the range".to_owned()),
    }
}

/// Bins with round edges around `lowest` and `highest`. The bins are
/// half-open, so a highest value on an edge gets one bin more above it.
fn bins_around(lowest: MetricValue, highest: MetricValue) -> Result<ValueBins, String> {
    let cannot = || "its values cannot be divided into bins".to_owned();
    let limits = DistributionLimits::default();
    if let (MetricValue::Integer(low), MetricValue::Integer(high)) = (lowest, highest) {
        let count = i128::from(high) - i128::from(low) + 1;
        if let Ok(count @ 1..=BINS) = usize::try_from(count) {
            let upper = low as f64 + count as f64;
            return ValueBins::new(low as f64, upper, count, &limits).map_err(|_| cannot());
        }
    }
    let ticks = number_ticks(as_float(lowest), as_float(highest), BINS + 1);
    let (Some(&lower), Some(&upper)) = (ticks.first(), ticks.last()) else {
        return Err(cannot());
    };
    let count = ticks.len().saturating_sub(1).max(1);
    let bins = ValueBins::new(lower, upper, count, &limits).map_err(|_| cannot())?;
    if bins.place(highest) != BinPlacement::Above {
        return Ok(bins);
    }
    let step = (upper - lower) / count as f64;
    ValueBins::new(lower, upper + step, count + 1, &limits).map_err(|_| cannot())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edges(bins: &ValueBins) -> Vec<f64> {
        let mut edges: Vec<f64> = (0..bins.len())
            .filter_map(|index| bins.range(index))
            .map(|(low, _)| low)
            .collect();
        edges.extend(bins.range(bins.len() - 1).map(|(_, high)| high));
        edges
    }

    fn around(lowest: MetricValue, highest: MetricValue) -> ValueBins {
        match bins_around(lowest, highest) {
            Ok(bins) => bins,
            Err(why) => panic!("{why}"),
        }
    }

    #[test]
    fn the_edges_are_round_and_hold_the_lowest_and_the_highest() {
        let bins = around(MetricValue::Integer(3), MetricValue::Integer(97));
        assert_eq!(edges(&bins).first(), Some(&0.0));
        assert_eq!(edges(&bins).last(), Some(&100.0));
        assert_eq!(bins.len(), 20);
        let bins = around(MetricValue::Float(-0.013), MetricValue::Float(0.042));
        assert_eq!(bins.place(MetricValue::Float(-0.013)), BinPlacement::Bin(0));
        assert!(matches!(
            bins.place(MetricValue::Float(0.042)),
            BinPlacement::Bin(_)
        ));
        assert!((10..=BINS + 1).contains(&bins.len()));
    }

    #[test]
    fn a_few_integers_have_a_bin_each() {
        let bins = around(MetricValue::Integer(-3), MetricValue::Integer(9));
        assert_eq!(edges(&bins), (-3..=10).map(f64::from).collect::<Vec<_>>());
        let bins = around(MetricValue::Integer(4), MetricValue::Integer(4));
        assert_eq!(edges(&bins), [4.0, 5.0]);
        // More than that are divided as any numbers are.
        let bins = around(MetricValue::Integer(0), MetricValue::Integer(39));
        assert_eq!(bins.range(0), Some((0.0, 2.0)));
    }

    #[test]
    fn a_highest_value_on_an_edge_gets_a_bin_above_it() {
        let bins = around(MetricValue::Integer(0), MetricValue::Integer(100));
        assert_eq!(edges(&bins).last(), Some(&105.0));
        assert_eq!(bins.place(MetricValue::Integer(100)), BinPlacement::Bin(20));
        assert_eq!(bins.len(), 21);
    }

    #[test]
    fn one_value_is_in_a_bin_and_extremes_still_have_bins() {
        let bins = around(MetricValue::Integer(7), MetricValue::Integer(7));
        assert!(matches!(
            bins.place(MetricValue::Integer(7)),
            BinPlacement::Bin(_)
        ));
        let bins = around(
            MetricValue::Integer(i64::MIN),
            MetricValue::Integer(i64::MAX),
        );
        assert_eq!(
            bins.place(MetricValue::Integer(i64::MIN)),
            BinPlacement::Bin(0)
        );
        assert!(matches!(
            bins.place(MetricValue::Integer(i64::MAX)),
            BinPlacement::Bin(_)
        ));
        // Their span is no float: said, not divided.
        let huge = bins_around(MetricValue::Float(-f64::MAX), MetricValue::Float(f64::MAX));
        assert_eq!(
            huge.err().as_deref(),
            Some("its values cannot be divided into bins")
        );
    }
}
