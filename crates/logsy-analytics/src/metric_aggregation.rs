use logsy_parser::UtcTimestamp;

use crate::quantile_sketch::QuantileSketch;
use crate::{
    AggregationLimits, MetricSample, MetricStats, MetricValue, QUANTILE_METHOD, Quantile,
    QuantileLabel, TimeBuckets,
};

/// Aggregates metric samples into time buckets: exact count,
/// minimum, maximum, sum and mean per bucket, and quantile estimates from
/// a bounded-memory DDSketch labelled with its error bound.
///
/// Samples may arrive in any order. Memory is bounded by the
/// [`AggregationLimits`]; nothing grows with the number of samples.
#[derive(Debug)]
pub struct MetricAggregator {
    buckets: TimeBuckets,
    relative_accuracy: f64,
    states: Vec<(MetricStats, QuantileSketch)>,
    outside_range: u64,
}

impl MetricAggregator {
    /// An aggregator over `buckets`, with quantile sketches within
    /// `limits`.
    pub fn new(buckets: TimeBuckets, limits: &AggregationLimits) -> Self {
        let empty = (MetricStats::default(), QuantileSketch::new(limits));
        Self {
            states: vec![empty; buckets.len()],
            buckets,
            relative_accuracy: limits.relative_accuracy(),
            outside_range: 0,
        }
    }

    /// Adds one sample to the bucket containing its time, or counts it as
    /// outside the range.
    pub fn add(&mut self, sample: &MetricSample) {
        let Some((stats, sketch)) = self
            .buckets
            .index_of(sample.timestamp.instant())
            .and_then(|index| self.states.get_mut(index))
        else {
            self.outside_range = self.outside_range.saturating_add(1);
            return;
        };
        stats.add(sample);
        sketch.add(match sample.value {
            // Rounding to the nearest float changes the value by at most
            // 2^-53 of it, far below any accepted accuracy.
            MetricValue::Integer(value) => value as f64,
            MetricValue::Float(value) => value,
        });
    }

    /// The summary of every bucket, in time order.
    pub fn finish(self) -> BucketSeries {
        let buckets = self
            .states
            .into_iter()
            .enumerate()
            .filter_map(|(index, (stats, sketch))| {
                let (start, end) = self.buckets.range(index)?;
                Some(BucketSummary {
                    start,
                    end,
                    stats,
                    sketch,
                    relative_accuracy: self.relative_accuracy,
                })
            })
            .collect();
        BucketSeries {
            buckets,
            outside_range: self.outside_range,
        }
    }
}

/// Every bucket of an aggregation, in time order, empty ones included.
#[derive(Clone, Debug)]
pub struct BucketSeries {
    buckets: Vec<BucketSummary>,
    outside_range: u64,
}

impl BucketSeries {
    /// The buckets, in time order.
    pub fn buckets(&self) -> &[BucketSummary] {
        &self.buckets
    }

    /// Samples whose time was outside the aggregation's range: counted,
    /// not aggregated.
    pub fn outside_range(&self) -> u64 {
        self.outside_range
    }

    /// Samples aggregated into some bucket.
    pub fn total_count(&self) -> u64 {
        self.buckets
            .iter()
            .map(|bucket| bucket.stats.count())
            .fold(0, u64::saturating_add)
    }
}

/// One time bucket's statistics. The extremes link to their samples; the
/// bucket's other contributors are the samples whose time lies in
/// `[start, end)`, which drill-down resolves by reading again.
#[derive(Clone, Debug)]
pub struct BucketSummary {
    start: UtcTimestamp,
    end: UtcTimestamp,
    stats: MetricStats,
    sketch: QuantileSketch,
    relative_accuracy: f64,
}

impl BucketSummary {
    /// The bucket's first instant.
    pub fn start(&self) -> UtcTimestamp {
        self.start
    }

    /// The instant after the bucket (excluded).
    pub fn end(&self) -> UtcTimestamp {
        self.end
    }

    /// The exact statistics.
    pub fn stats(&self) -> &MetricStats {
        &self.stats
    }

    /// The estimated `q`-quantile, or `None` for an empty bucket. See
    /// [`quantile_label`](Self::quantile_label) for its error bound.
    pub fn quantile(&self, q: Quantile) -> Option<f64> {
        self.sketch.quantile(q)
    }

    /// The method and error bound of [`quantile`](Self::quantile), for the
    /// chart's label.
    pub fn quantile_label(&self) -> QuantileLabel {
        QuantileLabel {
            method: QUANTILE_METHOD,
            relative_accuracy: self.relative_accuracy,
            lowest_collapsed: self.sketch.collapsed(),
        }
    }
}
