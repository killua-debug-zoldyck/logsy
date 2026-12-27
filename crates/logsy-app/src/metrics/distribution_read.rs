//! The pass that reads the distribution of one series: its values
//! again, from the same frozen sources, into bins around those the first
//! pass found, in all and per time bucket.

use std::ops::ControlFlow;

use logsy_analytics::{
    BucketSeries, DistributionLimits, MetricDefinition, MetricSourceOutcome, TimeBuckets,
    TimedSource, ValueHeatmap, ValueHistogram, extract_metric,
};
use logsy_model::CancellationToken;
use logsy_parser::SearchConfig;

use super::SeriesDistribution;
use super::distribution_bins::bins_of;
use super::metrics_read::PROGRESS_EVERY;
use super::read_so_far::ReadSoFar;
use crate::Progress;
use crate::source_reading::Passes;

/// What one series' values are read with.
pub(super) struct Values<'v, 'i> {
    pub(super) inputs: &'v [TimedSource<'i>],
    pub(super) metric: &'v MetricDefinition,
    pub(super) search: &'v SearchConfig,
    pub(super) cancel: &'v CancellationToken,
}

/// The distribution of the values that `summary` holds, read again from
/// `values`; `None` if it was cancelled. Only values within `buckets` are
/// counted, as in `summary`. Why there is none is said in words: no values,
/// or a source that could not be read again.
pub(super) fn read_distribution<P: FnMut(Progress)>(
    values: &Values<'_, '_>,
    summary: &BucketSeries,
    buckets: TimeBuckets,
    passes: &mut Passes<'_, P>,
) -> Option<Result<SeriesDistribution, String>> {
    let bins = match bins_of(summary) {
        Ok(bins) => bins,
        Err(why) => {
            passes.end_pass(values.inputs);
            return Some(Err(why));
        }
    };
    let mut histogram = ValueHistogram::new(bins);
    let mut heatmap = ValueHeatmap::new(buckets, bins, &DistributionLimits::default())
        .map_err(|error| error.to_string());
    let read = ReadSoFar::new(values.inputs);
    let mut seen = 0u64;
    let reports = extract_metric(
        values.inputs,
        values.metric,
        values.search,
        values.cancel,
        |sample| {
            if buckets.index_of(sample.timestamp.instant()).is_some() {
                histogram.add(&sample);
            }
            if let Ok(heatmap) = &mut heatmap {
                heatmap.add(&sample);
            }
            seen = seen.wrapping_add(1);
            if seen.is_multiple_of(PROGRESS_EVERY) {
                let event = sample.event.provenance();
                passes.tell(read.at(event.source(), event.span().end().get()));
            }
            ControlFlow::Continue(())
        },
    );
    passes.end_pass(values.inputs);
    for report in reports {
        match report.result {
            Ok(MetricSourceOutcome::Cancelled) => return None,
            Ok(_) => {}
            Err(error) => return Some(Err(format!("a source could not be read again: {error}"))),
        }
    }
    Some(Ok(SeriesDistribution { histogram, heatmap }))
}
