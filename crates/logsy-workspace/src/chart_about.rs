//! `about.csv`: what the numbers of an exported chart are and what they leave
//! out, as `key,value` rows.

use logsy_analytics::{
    BucketSeries, BucketSummary, EventFrequency, FrequencyBucket, MetricCounts, QUANTILE_METHOD,
    TopValues, ValueBins, ValueHeatmap,
};
use logsy_parser::{Unit, UtcTimestamp};

use crate::chart_export::{ChosenBuckets, PICTURE_FILE};
use crate::csv_text::CsvRow;
use crate::new_file::NewFile;
use crate::{ChartData, ChartExport, ExportError};

/// A bucket's start and end.
type Ends = (UtcTimestamp, UtcTimestamp);

/// The export's format name and version.
const FORMAT: &str = "logsy-chart-data";
const VERSION: u32 = 1;

/// How to read guarded text, for whoever opens the files without this
/// documentation.
const TEXT_GUARD: &str = "text that a spreadsheet could run as a formula, or that starts with an \
                          apostrophe, has one apostrophe added in front; drop it to get the \
                          original";

/// Writes everything known before the rows, for the `chosen` buckets: all
/// but the last two keys.
pub(crate) fn describe(
    export: &ChartExport<'_>,
    chosen: &ChosenBuckets,
    file: &mut NewFile,
) -> Result<(), ExportError> {
    let mut about = About { file, chosen };
    about.row("key", |row| row.plain("value"))?;
    about.word("format", FORMAT)?;
    about.number("version", VERSION.into())?;
    about.word("text_guard", TEXT_GUARD)?;
    about.word(
        "times",
        "UTC; ranges include their start and exclude their end",
    )?;
    about.text("title", export.title)?;
    match &export.data {
        ChartData::MetricSeries {
            metric,
            unit,
            series,
            counts,
            ..
        } => {
            about.word("kind", "metric_series")?;
            about.metric(metric, *unit)?;
            about.series(series)?;
            about.extraction(counts)?;
        }
        ChartData::EventFrequency {
            frequency,
            query_names,
        } => {
            about.word("kind", "event_frequency")?;
            about.frequency(frequency, query_names)?;
        }
        ChartData::Histogram {
            metric,
            unit,
            histogram,
            counts,
        } => {
            about.word("kind", "histogram")?;
            about.metric(metric, *unit)?;
            about.bins(histogram.bins())?;
            about.number("samples", histogram.total())?;
            about.number("samples_below", histogram.below())?;
            about.number("samples_above", histogram.above())?;
            about.extraction(counts)?;
        }
        ChartData::Heatmap {
            metric,
            unit,
            heatmap,
            counts,
        } => {
            about.word("kind", "heatmap")?;
            about.metric(metric, *unit)?;
            about.heatmap(heatmap)?;
            about.extraction(counts)?;
        }
        ChartData::TopValues { field, values } => {
            about.word("kind", "top_values")?;
            about.text("field", field)?;
            about.top_values(values)?;
        }
    }
    if let Some(picture) = export.picture {
        about.word("picture", PICTURE_FILE)?;
        about.text("picture_drawn", picture.drawn)?;
    }
    for source in export.sources {
        let id = source.id.get();
        about.text(&format!("source_{id}_path"), &source.path.to_string_lossy())?;
        about.word(&format!("source_{id}_read"), source.coverage.name())?;
    }
    Ok(())
}

struct About<'f> {
    file: &'f mut NewFile,
    chosen: &'f ChosenBuckets,
}

impl About<'_> {
    fn row(
        &mut self,
        key: &str,
        value: impl FnOnce(&mut CsvRow) -> &mut CsvRow,
    ) -> Result<(), ExportError> {
        let mut row = CsvRow::default();
        row.plain(key);
        value(&mut row);
        Ok(self.file.write(row.finish().as_bytes())?)
    }

    fn number(&mut self, key: &str, value: u64) -> Result<(), ExportError> {
        self.row(key, |row| row.plain(value))
    }

    /// Text that Logsy wrote.
    fn word(&mut self, key: &str, value: &str) -> Result<(), ExportError> {
        self.row(key, |row| row.text(value))
    }

    /// Text from a log, a path or the user; the same guard applies to both.
    fn text(&mut self, key: &str, value: &str) -> Result<(), ExportError> {
        self.word(key, value)
    }

    fn metric(&mut self, name: &str, unit: Option<Unit>) -> Result<(), ExportError> {
        self.text("metric", name)?;
        self.word("unit", unit.map_or("", Unit::symbol))
    }

    /// The exported buckets: their number, range and width. With chosen
    /// buckets, also those of the whole chart, `all` of them; `ends` gives
    /// the start and end of one.
    fn range(
        &mut self,
        all: usize,
        ends: impl Fn(usize) -> Option<Ends>,
    ) -> Result<(), ExportError> {
        let range = self.chosen.range.clone();
        self.number("buckets", range.len() as u64)?;
        let first = ends(range.start);
        if let (Some((start, first_end)), Some((_, end))) = (first, last(range, &ends)) {
            self.row("range_start", |row| row.plain(start))?;
            self.row("range_end", |row| row.plain(end))?;
            // Every bucket has this width except the last, which the range
            // may cut short.
            let width = seconds_between(start, first_end);
            self.row("bucket_width_seconds", |row| row.plain(width))?;
        }
        if !self.chosen.chosen {
            return Ok(());
        }
        self.number("charted_buckets", all as u64)?;
        if let (Some((start, _)), Some((_, end))) = (ends(0), last(0..all, &ends)) {
            self.row("charted_range_start", |row| row.plain(start))?;
            self.row("charted_range_end", |row| row.plain(end))?;
        }
        Ok(())
    }

    /// With chosen buckets, what the other buckets hold, as `key`.
    fn not_exported(&mut self, key: &str, count: u64) -> Result<(), ExportError> {
        if !self.chosen.chosen {
            return Ok(());
        }
        self.number(key, count)
    }

    fn series(&mut self, series: &BucketSeries) -> Result<(), ExportError> {
        let all = series.buckets();
        let ends = |bucket: &BucketSummary| (bucket.start(), bucket.end());
        self.range(all.len(), |index| all.get(index).map(ends))?;
        let buckets = all.get(self.chosen.range.clone()).unwrap_or_default();
        self.word(
            "count_min_max_sum_mean",
            "exact, over every sample in the bucket",
        )?;
        self.word("quantile_method", QUANTILE_METHOD)?;
        if let Some(bucket) = buckets.first() {
            let accuracy = bucket.quantile_label().relative_accuracy;
            self.row("quantile_relative_accuracy", |row| row.float(accuracy))?;
        }
        let collapsed = buckets
            .iter()
            .filter(|bucket| bucket.quantile_label().lowest_collapsed)
            .count();
        self.number("buckets_with_collapsed_quantiles", collapsed as u64)?;
        self.word(
            "collapsed_quantiles",
            "the lowest values of such a bucket exceeded the sketch, so its low quantiles may be \
             outside the accuracy",
        )?;
        let in_range = buckets.iter().fold(0u64, |sum, bucket| {
            sum.saturating_add(bucket.stats().count())
        });
        self.number("samples_in_range", in_range)?;
        let others = series.total_count().saturating_sub(in_range);
        self.not_exported("samples_in_buckets_not_exported", others)?;
        self.number("samples_outside_range", series.outside_range())
    }

    fn heatmap(&mut self, heatmap: &ValueHeatmap) -> Result<(), ExportError> {
        let time = heatmap.time_buckets();
        self.range(time.len(), |index| time.range(index))?;
        self.bins(heatmap.value_bins())?;
        self.number("samples", heatmap.total())?;
        let bins = heatmap.value_bins().len();
        let in_bucket = |row: usize| {
            let placed = [heatmap.below(row), heatmap.above(row)].into_iter();
            let cells = (0..bins).map(|bin| heatmap.count(row, bin));
            placed
                .chain(cells)
                .flatten()
                .fold(0u64, u64::saturating_add)
        };
        let exported = self.chosen.range.clone().map(in_bucket);
        let exported = exported.fold(0u64, u64::saturating_add);
        let outside = heatmap.outside_time_range();
        let others = heatmap
            .total()
            .saturating_sub(outside)
            .saturating_sub(exported);
        self.not_exported("samples_in_buckets_not_exported", others)?;
        self.number("samples_outside_range", outside)
    }

    fn bins(&mut self, bins: &ValueBins) -> Result<(), ExportError> {
        self.number("bins", bins.len() as u64)?;
        let last = bins.len().checked_sub(1);
        if let (Some((start, _)), Some((_, end))) =
            (bins.range(0), last.and_then(|index| bins.range(index)))
        {
            self.row("value_start", |row| row.float(start))?;
            self.row("value_end", |row| row.float(end))?;
        }
        Ok(())
    }

    /// The events that gave no sample, so none is missing without a trace.
    fn extraction(&mut self, counts: &MetricCounts) -> Result<(), ExportError> {
        for (key, value) in [
            ("events_read", counts.records),
            ("events_with_sample", counts.samples),
            ("events_missing_value", counts.missing_values),
            ("events_invalid_value", counts.invalid_values),
            ("events_missing_time", counts.missing_timestamps),
            ("events_invalid_time", counts.invalid_timestamps),
            ("events_unplaced_time", counts.unplaced_timestamps),
            ("events_truncated", counts.truncated),
        ] {
            self.number(key, value)?;
        }
        Ok(())
    }

    fn frequency(
        &mut self,
        frequency: &EventFrequency,
        query_names: &[&str],
    ) -> Result<(), ExportError> {
        let all = frequency.buckets();
        let ends = |bucket: &FrequencyBucket| (bucket.start(), bucket.end());
        self.range(all.len(), |index| all.get(index).map(ends))?;
        let buckets = all.get(self.chosen.range.clone()).unwrap_or_default();
        for (number, name) in (1..).zip(query_names) {
            let number: u64 = number;
            self.text(&format!("query_{number}"), name)?;
        }
        let total = |buckets: &[FrequencyBucket]| {
            buckets
                .iter()
                .fold(0u64, |sum, bucket| sum.saturating_add(bucket.total()))
        };
        let in_range = total(buckets);
        self.number("events_in_range", in_range)?;
        let others = total(all).saturating_sub(in_range);
        self.not_exported("events_in_buckets_not_exported", others)?;
        let untimed = frequency.untimed();
        for (key, value) in [
            ("events_outside_range", frequency.outside_range()),
            ("events_missing_time", untimed.missing),
            ("events_invalid_time", untimed.invalid),
            ("events_unplaced_time", untimed.unplaced),
        ] {
            self.number(key, value)?;
        }
        Ok(())
    }

    fn top_values(&mut self, values: &TopValues) -> Result<(), ExportError> {
        for (key, value) in [
            ("events_with_value", values.with_value()),
            ("events_missing_value", values.missing()),
            ("events_invalid_value", values.invalid()),
            ("events_not_shown", values.not_shown()),
            ("events_untracked", values.untracked()),
            ("events_value_too_long", values.too_long()),
            ("distinct_values_tracked", values.distinct() as u64),
        ] {
            self.number(key, value)?;
        }
        let reached = values.distinct_limit_reached();
        self.row("distinct_value_limit_reached", |row| row.plain(reached))
    }
}

/// The ends of the last of `range`.
fn last(range: std::ops::Range<usize>, ends: &impl Fn(usize) -> Option<Ends>) -> Option<Ends> {
    ends(range.end.checked_sub(1)?).filter(|_| !range.is_empty())
}

/// The seconds from `start` to `end`, exactly, without trailing zeros.
fn seconds_between(start: UtcTimestamp, end: UtcTimestamp) -> String {
    const NANOS_PER_SECOND: i128 = 1_000_000_000;
    let nanos = |at: UtcTimestamp| {
        i128::from(at.unix_seconds()) * NANOS_PER_SECOND + i128::from(at.subsec_nanos())
    };
    let width = nanos(end) - nanos(start);
    let seconds = width / NANOS_PER_SECOND;
    match width % NANOS_PER_SECOND {
        0 => seconds.to_string(),
        fraction => format!("{seconds}.{fraction:09}")
            .trim_end_matches('0')
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use logsy_parser::UtcTimestamp;

    use super::seconds_between;

    #[test]
    fn widths_are_exact() {
        let at = |seconds, nanos| UtcTimestamp::from_unix(seconds, nanos).expect("valid");
        assert_eq!(seconds_between(at(-60, 0), at(0, 0)), "60");
        assert_eq!(seconds_between(at(0, 0), at(0, 1_000_000)), "0.001");
        assert_eq!(seconds_between(at(0, 999_999_999), at(2, 0)), "1.000000001");
        assert_eq!(seconds_between(at(0, 0), at(100, 500_000_000)), "100.5");
    }
}
