//! What the Metrics chart needs to be drawn, without drawing: where a value
//! is among the buckets, which values the buckets in view span, and the
//! unit they share.

use logsy_analytics::MetricValue;
use logsy_model::SourceId;
use logsy_parser::{Unit, UtcTimestamp};

use super::{ActiveMetrics, MetricLine};

/// `value` as a float, for drawing: an integer beyond 2^53 is rounded.
pub(crate) fn as_float(value: MetricValue) -> f64 {
    match value {
        MetricValue::Integer(value) => value as f64,
        MetricValue::Float(value) => value,
    }
}

impl ActiveMetrics {
    /// The bucket of the instant `at`, and how far into it `at` is, from 0
    /// at its start towards 1 at its end; `None` outside the buckets.
    pub fn place(&self, at: UtcTimestamp) -> Option<(usize, f64)> {
        let buckets = self.charted.as_ref()?.buckets?;
        let index = buckets.index_of(at)?;
        let (start, end) = buckets.range(index)?;
        let width = end.distance(start).as_nanos() as f64;
        let into = at.distance(start).as_nanos() as f64;
        Some((index, if width > 0.0 { into / width } else { 0.0 }))
    }

    /// The lowest and highest value that `line` draws in the buckets in
    /// view, over every series: for the values, the smallest and largest of
    /// each bucket; `None` if there is none in view.
    pub fn span_in_view(&self, line: MetricLine) -> Option<(f64, f64)> {
        let mut span: Option<(f64, f64)> = None;
        let mut take = |value: f64| {
            let (low, high) = span.get_or_insert((value, value));
            *low = low.min(value);
            *high = high.max(value);
        };
        for (index, series) in self.series().iter().enumerate() {
            let buckets = series.summary().buckets();
            for bucket in self.window().range() {
                if line != MetricLine::Values {
                    if let Some(value) = self.line_value(index, bucket, line) {
                        take(value);
                    }
                    continue;
                }
                let Some(stats) = buckets.get(bucket).map(|one| one.stats()) else {
                    continue;
                };
                for extreme in [stats.min(), stats.max()].into_iter().flatten() {
                    take(as_float(extreme.value));
                }
            }
        }
        span
    }

    /// The unit that every series is in, `Some(None)` if none has one;
    /// `None` if they differ.
    pub fn common_unit(&self) -> Option<Option<Unit>> {
        let mut units = self.series().iter().map(|series| series.unit());
        let first = units.next().unwrap_or(None);
        units.all(|unit| unit == first).then_some(first)
    }

    /// The sources read, each with its name.
    pub fn read_sources(&self) -> impl Iterator<Item = (SourceId, &str)> {
        let read = self.charted.iter().flat_map(|charted| charted.read.iter());
        read.map(|one| (one.source, one.label.as_str()))
    }
}
