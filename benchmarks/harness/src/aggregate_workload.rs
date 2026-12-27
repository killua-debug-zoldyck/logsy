use std::time::{Duration, Instant};

use logsy_analytics::{
    AggregationLimits, DEFAULT_MAX_BUCKETS, DEFAULT_MAX_SKETCH_BINS, DEFAULT_RELATIVE_ACCURACY,
    MetricAggregator, MetricSample, MetricValue, TimeBuckets,
};
use logsy_parser::{ParsedTimestamp, TimestampNormalizer};

use crate::spread_sequence::spread;
use crate::synthetic_events::{at_millis, event};
use crate::{BenchError, Report, RunPlan};

/// Synthetic values spread evenly in logarithm over this many powers of ten,
/// as latencies are.
const DECADES: f64 = 5.0;

/// Aggregating synthetic samples into time buckets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AggregateWorkload {
    /// Samples, one per millisecond.
    pub samples: u64,
    /// Time buckets.
    pub buckets: usize,
    /// Quantile sketch bins per sign.
    pub bins: usize,
    /// Quantile relative accuracy.
    pub accuracy: f64,
}

impl Default for AggregateWorkload {
    fn default() -> Self {
        Self {
            samples: 1_000_000,
            buckets: DEFAULT_MAX_BUCKETS,
            bins: DEFAULT_MAX_SKETCH_BINS,
            accuracy: DEFAULT_RELATIVE_ACCURACY,
        }
    }
}

/// Measures `aggregate_ns_per_sample`, once per run. Samples are made on the
/// fly, so their cost is included and no sample list inflates the memory.
///
/// # Errors
///
/// Returns a [`BenchError`] if there are fewer samples than buckets, no
/// bucket, or a limit is invalid.
pub fn run_aggregate(workload: AggregateWorkload, plan: &RunPlan) -> Result<Report, BenchError> {
    let buckets = workload.buckets as u64;
    if buckets == 0 || workload.samples < buckets {
        return Err(BenchError::invalid(
            "aggregation needs at least one bucket and one sample per bucket",
        ));
    }
    let limits = AggregationLimits::new(workload.buckets, workload.accuracy, workload.bins)?;
    let width = Duration::from_millis(workload.samples.div_ceil(buckets));
    let range = TimeBuckets::new(at_millis(0)?, at_millis(workload.samples)?, width, &limits)?;

    let mut nanos = Vec::new();
    let (mut aggregated, mut collapsed) = (0, 0);
    for _ in 0..plan.runs() {
        let mut normalizer = TimestampNormalizer::new(None, None);
        let started = Instant::now();
        let mut aggregator = MetricAggregator::new(range, &limits);
        for index in 0..workload.samples {
            aggregator.add(&sample(index, &mut normalizer)?);
        }
        let series = aggregator.finish();
        nanos.push(started.elapsed().as_nanos() as f64 / workload.samples as f64);
        aggregated = series.total_count();
        collapsed = series
            .buckets()
            .iter()
            .filter(|bucket| bucket.quantile_label().lowest_collapsed)
            .count();
    }
    let mut report = Report::new("aggregate");
    report.add_fact("runs", plan.runs());
    report.add_fact("samples", workload.samples);
    report.add_fact("buckets", workload.buckets);
    report.add_fact("bins", workload.bins);
    report.add_fact("accuracy", workload.accuracy);
    report.add_fact("aggregated", aggregated);
    report.add_fact("collapsed_buckets", collapsed);
    report.add_metric("aggregate_ns_per_sample", nanos)?;
    Ok(report)
}

fn sample(
    index: u64,
    normalizer: &mut TimestampNormalizer<'_>,
) -> Result<MetricSample, BenchError> {
    const STEPS: u64 = 1 << 20;
    let exponent = spread(index, STEPS) as f64 / STEPS as f64 * DECADES;
    let event = event(0, index)?;
    Ok(MetricSample {
        event,
        timestamp: normalizer
            .normalize(ParsedTimestamp::Utc(at_millis(index)?))
            .map_err(|error| BenchError::invalid(error.to_string()))?,
        value: MetricValue::Float(10_f64.powf(exponent)),
        value_span: event.span(),
    })
}
