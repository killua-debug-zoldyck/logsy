//! The header and rows of `data.csv`, for each kind of chart data.

use std::ops::Range;

use logsy_analytics::{
    BucketSeries, BucketSummary, FrequencyBucket, MetricExtremum, Quantile, TopValue, ValueBins,
    ValueHeatmap, ValueHistogram,
};
use logsy_model::{ByteSpan, EventRef};
use logsy_parser::{Severity, UtcTimestamp};

use crate::csv_text::CsvRow;
use crate::{ChartData, ExportError};

/// Takes a finished row; `false` stops the export.
type Sink<'s> = dyn FnMut(String) -> Result<bool, ExportError> + 's;

/// The columns of `data`.
pub(crate) fn header(data: &ChartData<'_>) -> String {
    let mut names: Vec<String> = Vec::new();
    let mut add = |columns: &[&str]| names.extend(columns.iter().map(|&name| name.to_owned()));
    const BUCKET: [&str; 2] = ["bucket_start", "bucket_end"];
    const BIN: [&str; 4] = ["placement", "bin_start", "bin_end", "count"];
    match data {
        ChartData::MetricSeries { quantiles, .. } => {
            add(&BUCKET);
            add(&["count"]);
            for extreme in ["min", "max"] {
                add(&[extreme]);
                for suffix in [
                    "at",
                    "source",
                    "generation",
                    "line",
                    "value_start",
                    "value_end",
                ] {
                    add(&[&format!("{extreme}_{suffix}")]);
                }
            }
            add(&["sum", "mean"]);
            for quantile in *quantiles {
                add(&[&format!("quantile_{:?}", quantile.value())]);
            }
            add(&["lowest_quantiles_collapsed"]);
        }
        ChartData::EventFrequency { query_names, .. } => {
            add(&BUCKET);
            add(&["total"]);
            add(&Severity::ALL.map(Severity::name));
            add(&["unknown_severity"]);
            for number in 1..=query_names.len() {
                add(&[&format!("query_{number}")]);
            }
        }
        ChartData::Histogram { .. } => add(&BIN),
        ChartData::Heatmap { .. } => {
            add(&BUCKET);
            add(&BIN);
        }
        ChartData::TopValues { .. } => add(&[
            "rank",
            "value",
            "count",
            "first_source",
            "first_generation",
            "first_line",
            "first_value_start",
            "first_value_end",
        ]),
    }
    let mut row = CsvRow::default();
    for name in names {
        row.plain(name);
    }
    row.finish()
}

/// Passes every row of `data` to `sink`, of the time buckets `buckets` for a
/// chart over time; `false` if it stopped. `buckets` is within the chart's.
pub(crate) fn write_rows(
    data: &ChartData<'_>,
    buckets: Range<usize>,
    mut sink: impl FnMut(String) -> Result<bool, ExportError>,
) -> Result<bool, ExportError> {
    let sink: &mut Sink<'_> = &mut sink;
    match data {
        ChartData::MetricSeries {
            series, quantiles, ..
        } => write_series(series, buckets, quantiles, sink),
        ChartData::EventFrequency { frequency, .. } => {
            let chosen = frequency.buckets().get(buckets).unwrap_or_default();
            all(chosen.iter().map(frequency_row), sink)
        }
        ChartData::Histogram { histogram, .. } => all(histogram_rows(histogram), sink),
        ChartData::Heatmap { heatmap, .. } => write_heatmap(heatmap, buckets, sink),
        ChartData::TopValues { values, .. } => {
            all((1..).zip(values.entries()).map(top_value_row), sink)
        }
    }
}

fn all(rows: impl Iterator<Item = CsvRow>, sink: &mut Sink<'_>) -> Result<bool, ExportError> {
    for row in rows {
        if !sink(row.finish())? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn write_series(
    series: &BucketSeries,
    buckets: Range<usize>,
    quantiles: &[Quantile],
    sink: &mut Sink<'_>,
) -> Result<bool, ExportError> {
    let chosen = series.buckets().get(buckets).unwrap_or_default();
    let rows = chosen.iter().map(|bucket| series_row(bucket, quantiles));
    all(rows, sink)
}

fn bucket_range(row: &mut CsvRow, (start, end): (UtcTimestamp, UtcTimestamp)) {
    row.plain(start).plain(end);
}

fn series_row(bucket: &BucketSummary, quantiles: &[Quantile]) -> CsvRow {
    let stats = bucket.stats();
    let mut row = CsvRow::default();
    bucket_range(&mut row, (bucket.start(), bucket.end()));
    row.plain(stats.count());
    extremum(&mut row, stats.min());
    extremum(&mut row, stats.max());
    // Without samples the engine's sum is zero, which would read as a value.
    optional(&mut row, stats.sum().filter(|_| stats.count() > 0));
    optional(&mut row, stats.mean());
    for &quantile in quantiles {
        optional(&mut row, bucket.quantile(quantile));
    }
    row.plain(bucket.quantile_label().lowest_collapsed);
    row
}

fn optional(row: &mut CsvRow, value: Option<f64>) {
    match value {
        Some(value) => row.float(value),
        None => row.empty(),
    };
}

/// An extreme value, its time and where exactly it was read.
fn extremum(row: &mut CsvRow, extremum: Option<MetricExtremum>) {
    let Some(extremum) = extremum else {
        for _ in 0..7 {
            row.empty();
        }
        return;
    };
    match extremum.value {
        logsy_analytics::MetricValue::Integer(value) => row.plain(value),
        logsy_analytics::MetricValue::Float(value) => row.float(value),
    };
    row.plain(extremum.at);
    origin(row, extremum.event, extremum.value_span);
}

/// The source, generation and line of an event, and a value's bytes in it.
fn origin(row: &mut CsvRow, event: EventRef, value: ByteSpan) {
    let provenance = event.provenance();
    row.plain(provenance.source().get())
        .plain(provenance.generation().get())
        .plain(event.lines().first())
        .plain(value.start().get())
        .plain(value.end().get());
}

fn frequency_row(bucket: &FrequencyBucket) -> CsvRow {
    let mut row = CsvRow::default();
    bucket_range(&mut row, (bucket.start(), bucket.end()));
    row.plain(bucket.total());
    for level in Severity::ALL {
        row.plain(bucket.severities().count(level));
    }
    row.plain(bucket.severities().unknown());
    for count in bucket.query_counts() {
        row.plain(count);
    }
    row
}

fn histogram_rows(histogram: &ValueHistogram) -> impl Iterator<Item = CsvRow> + '_ {
    let counts = histogram.counts();
    let placed = placements(
        histogram.bins(),
        histogram.below(),
        |bin| counts.get(bin).copied(),
        histogram.above(),
    );
    placed.map(|placed| {
        let mut row = CsvRow::default();
        placement(&mut row, placed);
        row
    })
}

fn write_heatmap(
    heatmap: &ValueHeatmap,
    buckets: Range<usize>,
    sink: &mut Sink<'_>,
) -> Result<bool, ExportError> {
    let time = heatmap.time_buckets();
    for (index, range) in buckets.filter_map(|index| Some((index, time.range(index)?))) {
        let cells = placements(
            heatmap.value_bins(),
            heatmap.below(index).unwrap_or(0),
            |bin| heatmap.count(index, bin),
            heatmap.above(index).unwrap_or(0),
        );
        let rows = cells.map(|placed| {
            let mut row = CsvRow::default();
            bucket_range(&mut row, range);
            placement(&mut row, placed);
            row
        });
        if !all(rows, sink)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Values below the bins, in one of them, or above them, with the edges that
/// bound them and their count.
struct Placed {
    name: &'static str,
    start: Option<f64>,
    end: Option<f64>,
    count: u64,
}

/// The rows of one set of bins: below, every bin, above.
fn placements(
    bins: &ValueBins,
    below: u64,
    count: impl Fn(usize) -> Option<u64>,
    above: u64,
) -> impl Iterator<Item = Placed> {
    let lower = bins.range(0).map(|(start, _)| start);
    let upper = bins.range(bins.len() - 1).map(|(_, end)| end);
    let first = Placed {
        name: "below",
        start: None,
        end: lower,
        count: below,
    };
    let last = Placed {
        name: "above",
        start: upper,
        end: None,
        count: above,
    };
    let within = (0..bins.len()).filter_map(move |index| {
        let (start, end) = bins.range(index)?;
        Some(Placed {
            name: "bin",
            start: Some(start),
            end: Some(end),
            count: count(index)?,
        })
    });
    std::iter::once(first)
        .chain(within)
        .chain(std::iter::once(last))
}

fn placement(row: &mut CsvRow, placed: Placed) {
    row.plain(placed.name);
    optional(row, placed.start);
    optional(row, placed.end);
    row.plain(placed.count);
}

fn top_value_row((rank, value): (u64, &TopValue)) -> CsvRow {
    let mut row = CsvRow::default();
    row.plain(rank).text(&value.value).plain(value.count);
    origin(&mut row, value.first, value.first_value_span);
    row
}
