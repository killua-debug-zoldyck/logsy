use std::ops::Range;
use std::path::Path;

use logsy_analytics::{
    BucketSeries, EventFrequency, MetricCounts, Quantile, TopValues, ValueHeatmap, ValueHistogram,
};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::Unit;

use crate::chart_about::describe;
use crate::chart_rows::{header, write_rows};
use crate::csv_text::CsvRow;
use crate::new_file::{NewFile, create_new_folder};
use crate::{ExportError, ExportOutcome, ExportSummary};

/// The file holding the chart's numbers.
const DATA_FILE: &str = "data.csv";
/// The file that says what the numbers are.
const ABOUT_FILE: &str = "about.csv";
/// The picture of the chart, if one is given.
pub(crate) const PICTURE_FILE: &str = "chart.png";

/// A chart's data to export, and where it came from.
#[derive(Clone, Debug)]
pub struct ChartExport<'a> {
    /// The chart's title.
    pub title: &'a str,
    /// The sources the data was computed from.
    pub sources: &'a [ChartSource<'a>],
    /// The data.
    pub data: ChartData<'a>,
    /// The time buckets to export, by index, for a chart over time: the
    /// ones chosen or in view. `None` exports all of them.
    pub buckets: Option<Range<usize>>,
    /// A picture of the chart, written beside its numbers.
    pub picture: Option<ChartPicture<'a>>,
}

/// A picture of a chart as it was drawn.
#[derive(Clone, Copy, Debug)]
pub struct ChartPicture<'a> {
    /// The picture, as PNG.
    pub png: &'a [u8],
    /// How the values were drawn: aggregated, or downsampled and how far.
    /// The numbers in `data.csv` are never downsampled, so only the picture
    /// can be.
    pub drawn: &'a str,
}

/// A source of a chart's data.
#[derive(Clone, Copy, Debug)]
pub struct ChartSource<'a> {
    /// The identity the data refers to.
    pub id: SourceId,
    /// Its path.
    pub path: &'a Path,
    /// How much of it the data covers.
    pub coverage: SourceCoverage,
}

/// How much of a source was read for a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCoverage {
    /// All of it.
    Complete,
    /// Part of it: reading was cancelled or stopped.
    Partial,
    /// It could not be read, or the metric or field does not apply to it.
    Failed,
}

impl SourceCoverage {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Failed => "failed",
        }
    }
}

/// The data of one chart, as `logsy-analytics` computed it.
#[derive(Clone, Copy, Debug)]
pub enum ChartData<'a> {
    /// A metric aggregated per time bucket.
    MetricSeries {
        /// The metric's name.
        metric: &'a str,
        /// Its unit, if it has one.
        unit: Option<Unit>,
        /// The aggregated buckets.
        series: &'a BucketSeries,
        /// The quantiles to export, in order.
        quantiles: &'a [Quantile],
        /// What extracting the metric counted, over all sources.
        counts: MetricCounts,
    },
    /// Events counted per time bucket, severity and query.
    EventFrequency {
        /// The counts.
        frequency: &'a EventFrequency,
        /// A name for each query, in the order they were counted.
        query_names: &'a [&'a str],
    },
    /// A metric's values counted per value bin.
    Histogram {
        /// The metric's name.
        metric: &'a str,
        /// Its unit, if it has one.
        unit: Option<Unit>,
        /// The counts.
        histogram: &'a ValueHistogram,
        /// What extracting the metric counted, over all sources.
        counts: MetricCounts,
    },
    /// A metric's values counted per time bucket and value bin.
    Heatmap {
        /// The metric's name.
        metric: &'a str,
        /// Its unit, if it has one.
        unit: Option<Unit>,
        /// The counts.
        heatmap: &'a ValueHeatmap,
        /// What extracting the metric counted, over all sources.
        counts: MetricCounts,
    },
    /// A field's most frequent values.
    TopValues {
        /// The field's name.
        field: &'a str,
        /// The ranking.
        values: &'a TopValues,
    },
}

/// Exports the data behind a chart as CSV into the new folder
/// `destination`, which must not exist.
///
/// The folder receives two RFC 4180 files in UTF-8:
///
/// - `data.csv`: a header and one row per bucket, bin, cell or value, with
///   exactly the numbers the engine computed: integers in full, floats in
///   their shortest exact form, and nothing (never zero) where there is no
///   value;
/// - `about.csv`: what the numbers are, as `key,value` rows: the bucket width
///   and range, the quantile method and its bound, everything that was left
///   out and counted (outside the range, in the buckets not chosen, without
///   a time, untracked, too long), how the picture was drawn, and the
///   sources. Its last row, `complete,true`, is written only after the other
///   files are on disk;
/// - `chart.png`, if a picture is given.
///
/// With `buckets`, only those time buckets are rows; the range and counts in
/// `about.csv` are theirs, and the chart's own range and the samples or
/// events of the other buckets are given beside them.
///
/// Text from logs, paths and users is guarded against running as a
/// spreadsheet formula: an apostrophe is put in front of it, as `about.csv`
/// says.
///
/// `cancel` is checked before every row. An export that stops early lacks the
/// `complete` row; Logsy never deletes it.
///
/// # Errors
///
/// Returns [`ExportError::QueryNames`] if the queries are not all named,
/// [`ExportError::Buckets`] if the chosen buckets are not the chart's, and
/// [`ExportError::DestinationExists`], [`ExportError::Create`] or
/// [`ExportError::Write`] for problems with the files.
pub fn export_chart_data(
    destination: &Path,
    export: &ChartExport<'_>,
    cancel: &CancellationToken,
) -> Result<ExportOutcome, ExportError> {
    let chosen = check(export)?;
    write_export(destination, export, &chosen, cancel)
}

/// Exports several charts, such as the series of one chart, into the new
/// folder `destination`: each into a folder of its own in it, `chart_1`,
/// `chart_2` and so on in order, exactly as [`export_chart_data`] does. Each
/// is marked complete by itself.
///
/// Every chart is checked before anything is written. A cancelled export
/// stops at the chart it is in; the charts after it are not written.
///
/// # Errors
///
/// As [`export_chart_data`], for the first chart that fails.
pub fn export_charts(
    destination: &Path,
    exports: &[ChartExport<'_>],
    cancel: &CancellationToken,
) -> Result<ExportOutcome, ExportError> {
    let chosen = exports.iter().map(check).collect::<Result<Vec<_>, _>>()?;
    create_new_folder(destination)?;
    let mut total = ExportSummary {
        records: 0,
        bytes: 0,
        redactions: 0,
    };
    for (number, (export, chosen)) in (1u64..).zip(exports.iter().zip(&chosen)) {
        let part = destination.join(format!("chart_{number}"));
        match write_export(&part, export, chosen, cancel)? {
            ExportOutcome::Completed(summary) => {
                total.records = total.records.saturating_add(summary.records);
                total.bytes = total.bytes.saturating_add(summary.bytes);
            }
            ExportOutcome::Cancelled { records } => {
                return Ok(ExportOutcome::Cancelled {
                    records: total.records.saturating_add(records),
                });
            }
        }
    }
    Ok(ExportOutcome::Completed(total))
}

/// What can be refused before anything is written: the buckets to export.
fn check(export: &ChartExport<'_>) -> Result<ChosenBuckets, ExportError> {
    check_query_names(&export.data)?;
    chosen_buckets(export)
}

/// Writes `export` into the new folder `destination`.
fn write_export(
    destination: &Path,
    export: &ChartExport<'_>,
    chosen: &ChosenBuckets,
    cancel: &CancellationToken,
) -> Result<ExportOutcome, ExportError> {
    create_new_folder(destination)?;
    let mut data = NewFile::create(destination.join(DATA_FILE))?;
    let mut about = NewFile::create(destination.join(ABOUT_FILE))?;
    describe(export, chosen, &mut about)?;

    data.write(header(&export.data).as_bytes())?;
    let mut rows = 0u64;
    let completed = write_rows(&export.data, chosen.range.clone(), |row| {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        data.write(row.as_bytes())?;
        rows += 1;
        Ok(true)
    })?;
    data.finish()?;
    if !completed {
        about.finish()?;
        return Ok(ExportOutcome::Cancelled { records: rows });
    }
    if let Some(picture) = export.picture {
        let mut file = NewFile::create(destination.join(PICTURE_FILE))?;
        file.write(picture.png)?;
        file.finish()?;
    }
    for (key, value) in [("rows", rows.to_string()), ("complete", "true".to_owned())] {
        let mut row = CsvRow::default();
        row.plain(key).plain(value);
        about.write(row.finish().as_bytes())?;
    }
    about.finish()?;
    Ok(ExportOutcome::Completed(ExportSummary {
        records: rows,
        bytes: data.len(),
        redactions: 0,
    }))
}

/// The time buckets to export, out of all the chart has.
#[derive(Clone, Debug)]
pub(crate) struct ChosenBuckets {
    /// The buckets that are rows.
    pub(crate) range: Range<usize>,
    /// Whether they were chosen, so that the rest is described too.
    pub(crate) chosen: bool,
}

/// The buckets to export: those chosen, if they are the chart's, or all.
fn chosen_buckets(export: &ChartExport<'_>) -> Result<ChosenBuckets, ExportError> {
    let available = match &export.data {
        ChartData::MetricSeries { series, .. } => Some(series.buckets().len()),
        ChartData::EventFrequency { frequency, .. } => Some(frequency.buckets().len()),
        ChartData::Heatmap { heatmap, .. } => Some(heatmap.time_buckets().len()),
        ChartData::Histogram { .. } | ChartData::TopValues { .. } => None,
    };
    let Some(chosen) = export.buckets.clone() else {
        return Ok(ChosenBuckets {
            range: 0..available.unwrap_or(0),
            chosen: false,
        });
    };
    match available {
        Some(len) if chosen.start < chosen.end && chosen.end <= len => Ok(ChosenBuckets {
            range: chosen,
            chosen: true,
        }),
        _ => Err(ExportError::Buckets { chosen, available }),
    }
}

/// Columns are numbered, so without a name for each query nobody could tell
/// them apart.
fn check_query_names(data: &ChartData<'_>) -> Result<(), ExportError> {
    let ChartData::EventFrequency {
        frequency,
        query_names,
    } = data
    else {
        return Ok(());
    };
    // Every bucket counts the same queries, and there is always a bucket.
    let queries = frequency
        .buckets()
        .first()
        .map_or(0, |bucket| bucket.query_counts().len());
    if queries == query_names.len() {
        return Ok(());
    }
    Err(ExportError::QueryNames {
        queries,
        names: query_names.len(),
    })
}
