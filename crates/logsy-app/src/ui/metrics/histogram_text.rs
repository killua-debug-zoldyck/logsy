//! What the histogram of a series says in words: its totals,
//! exactly, what is in no bin, and the values of some bins; and the words
//! that the heatmap shares with it.

use std::ops::Range;

use logsy_analytics::{ValueBins, ValueHistogram};

use super::metrics_text::{number, series_name, values};
use crate::ChartedSeries;
use crate::ui::number_text::grouped;

/// " ms" after a number, or nothing without a unit.
pub(super) fn unit_after(series: &ChartedSeries) -> String {
    series
        .unit()
        .map_or_else(String::new, |unit| format!(" {}", unit.symbol()))
}

/// An edge or a width: a whole number with its digits grouped, as on the
/// axis, any other with at most 6 decimals.
pub(super) fn edge_text(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        let digits = grouped(value.abs() as u64);
        return if value < 0.0 {
            format!("-{digits}")
        } else {
            digits
        };
    }
    number(value)
}

/// "from 0 to 10 ms": from the lower edge of the first of `bins` to the
/// upper edge of the last.
pub(super) fn span(series: &ChartedSeries, edges: &ValueBins, bins: Range<usize>) -> String {
    let low = edges.range(bins.start).map(|(low, _)| low);
    let high = edges
        .range(bins.end.saturating_sub(1))
        .map(|(_, high)| high);
    match (low, high) {
        (Some(low), Some(high)) => format!(
            "from {} to {}{}",
            edge_text(low),
            edge_text(high),
            unit_after(series)
        ),
        _ => String::new(),
    }
}

/// The bins, their width and what they span: "10 bins of 1 ms, from 0 to
/// 10 ms".
pub(super) fn bins_of(series: &ChartedSeries, bins: &ValueBins) -> String {
    let width = bins.range(0).map_or(0.0, |(low, high)| high - low);
    let count = match bins.len() {
        1 => "1 bin".to_owned(),
        count => format!("{} bins", grouped(count as u64)),
    };
    format!(
        "{count} of {}{}, {}",
        edge_text(width),
        unit_after(series),
        span(series, bins, 0..bins.len()),
    )
}

/// Every value the histogram counts, with its bins and what is below and
/// above them: "took (ms): 100 values in 10 bins of 1 ms, from 0 to 10 ms;
/// none below or above them."
pub(super) fn totals(series: &ChartedSeries, histogram: &ValueHistogram) -> String {
    format!(
        "{}: {} in {}; {}.",
        series_name(series),
        values(histogram.total()),
        bins_of(series, histogram.bins()),
        beyond(histogram.below(), histogram.above(), "them"),
    )
}

/// The values below and above the bins, called `them`: there are any only
/// when an integer is beyond the precision of the edges.
pub(super) fn beyond(below: u64, above: u64, them: &str) -> String {
    match (below, above) {
        (0, 0) => format!("none below or above {them}"),
        (below, above) => format!(
            "{} below and {} above {them}",
            grouped(below),
            grouped(above)
        ),
    }
}

/// The values of `series` outside its time range, which are in no bin, if
/// there are any.
pub(super) fn outside(series: &ChartedSeries) -> Option<String> {
    match series.summary().outside_range() {
        0 => None,
        1 => Some("1 value outside the time range is in no bin.".to_owned()),
        count => Some(format!(
            "{} outside the time range are in no bin.",
            values(count)
        )),
    }
}

/// What `bins` hold together: "Bin 1 of 10, from 0 to 1 ms: 10 values".
pub(super) fn bins_text(
    series: &ChartedSeries,
    histogram: &ValueHistogram,
    bins: Range<usize>,
) -> String {
    let total = grouped(histogram.bins().len() as u64);
    let which = if bins.len() == 1 {
        format!("Bin {} of {total}", bins.start + 1)
    } else {
        format!("Bins {} to {} of {total}", bins.start + 1, bins.end)
    };
    let counts = histogram.counts().get(bins.clone()).unwrap_or_default();
    let count = counts
        .iter()
        .fold(0, |sum: u64, one| sum.saturating_add(*one));
    format!(
        "{which}, {}: {}",
        span(series, histogram.bins(), bins),
        values(count)
    )
}

/// Why `series` has no histogram.
pub(super) fn no_histogram(series: &ChartedSeries, why: &str) -> String {
    format!("{} has no histogram: {why}.", series_name(series))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_written_as_the_axis_writes_them() {
        assert_eq!(edge_text(30_000.0), "30,000");
        assert_eq!(edge_text(-2_500.0), "-2,500");
        assert_eq!(edge_text(0.0), "0");
        assert_eq!(edge_text(-0.0), "0");
        assert_eq!(edge_text(0.30000000000000004), "0.3");
        assert_eq!(edge_text(1e300), number(1e300));
    }

    #[test]
    fn values_below_and_above_the_bins_are_counted_exactly() {
        assert_eq!(beyond(0, 0, "them"), "none below or above them");
        assert_eq!(beyond(1, 0, "them"), "1 below and 0 above them");
        assert_eq!(
            beyond(0, 12_345, "the bins"),
            "0 below and 12,345 above the bins"
        );
    }
}
