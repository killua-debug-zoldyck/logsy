//! What the heatmap of a series says in words: its totals, exactly,
//! and the counts of each bin in some time buckets.

use std::ops::Range;

use logsy_analytics::ValueHeatmap;

use super::histogram_text::{beyond, bins_of, span};
use super::metrics_text::{series_name, values};
use crate::ChartedSeries;
use crate::ui::chart::{period, width};
use crate::ui::number_text::grouped;

/// The sum of `count` over `rows`.
fn sum(rows: Range<usize>, count: impl Fn(usize) -> Option<u64>) -> u64 {
    rows.filter_map(count).fold(0, u64::saturating_add)
}

/// Every value in the time range, with the buckets and bins and what is
/// below and above the bins: "took (ms): 100 values in 119 buckets of 500
/// ms and 10 bins of 1 ms, from 0 to 10 ms; none below or above the bins."
pub(super) fn totals(series: &ChartedSeries, heatmap: &ValueHeatmap) -> String {
    let time = heatmap.time_buckets();
    let rows = 0..time.len();
    let in_range = heatmap.total().saturating_sub(heatmap.outside_time_range());
    let buckets = match time.len() {
        1 => "1 bucket".to_owned(),
        count => format!("{} buckets", grouped(count as u64)),
    };
    let width = time
        .range(0)
        .map_or_else(String::new, |(start, end)| width(start, end));
    format!(
        "{}: {} in {buckets} of {width} and {}; {}.",
        series_name(series),
        values(in_range),
        bins_of(series, heatmap.value_bins()),
        beyond(
            sum(rows.clone(), |row| heatmap.below(row)),
            sum(rows, |row| heatmap.above(row)),
            "the bins"
        ),
    )
}

/// What `buckets` hold, bin by bin: "Bucket 1 of 119: 2026-03-01 09:00:00
/// to 09:00:00.500 UTC: 1 value; from 0 to 1 ms: 1". Bins without a value
/// are left out.
pub(super) fn buckets_text(
    series: &ChartedSeries,
    heatmap: &ValueHeatmap,
    buckets: Range<usize>,
) -> String {
    let time = heatmap.time_buckets();
    let total = grouped(time.len() as u64);
    let which = if buckets.len() == 1 {
        format!("Bucket {} of {total}", buckets.start + 1)
    } else {
        format!(
            "Buckets {} to {} of {total}",
            buckets.start + 1,
            buckets.end
        )
    };
    let when = time
        .time_range(buckets.clone())
        .map_or_else(String::new, |range| period(range.start(), range.end()));
    let bins = heatmap.value_bins();
    let counts: Vec<(usize, u64)> = (0..bins.len())
        .map(|bin| (bin, sum(buckets.clone(), |row| heatmap.count(row, bin))))
        .filter(|(_, count)| *count > 0)
        .collect();
    let below = sum(buckets.clone(), |row| heatmap.below(row));
    let above = sum(buckets, |row| heatmap.above(row));
    let all = counts
        .iter()
        .fold(below.saturating_add(above), |all, (_, count)| {
            all.saturating_add(*count)
        });
    if all == 0 {
        return format!("{which}: {when}: no value");
    }
    let mut parts: Vec<String> = counts
        .iter()
        .map(|(bin, count)| {
            format!(
                "{}: {}",
                span(series, bins, *bin..*bin + 1),
                grouped(*count)
            )
        })
        .collect();
    if below > 0 || above > 0 {
        parts.push(beyond(below, above, "the bins"));
    }
    format!("{which}: {when}: {}; {}", values(all), parts.join(", "))
}

/// Why `series` has no heatmap.
pub(super) fn no_heatmap(series: &ChartedSeries, why: &str) -> String {
    format!("{} has no heatmap: {why}.", series_name(series))
}
