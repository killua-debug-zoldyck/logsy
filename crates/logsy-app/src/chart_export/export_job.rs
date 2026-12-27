//! What a chart export writes, owned so that a task can write it, and the
//! writing itself.

use std::ops::Range;
use std::path::PathBuf;

use logsy_analytics::{BucketSeries, EventFrequency, MetricCounts, Quantile};
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::Unit;
use logsy_workspace::{
    ChartData, ChartExport, ChartPicture, ChartSource, ExportOutcome, SourceCoverage,
    export_chart_data, export_charts,
};

use super::ChartShot;
use super::png_picture::encode;
use crate::MetricLine;

/// One chart's numbers, sources and picture, and where they go.
pub(crate) struct ExportJob {
    pub(crate) destination: PathBuf,
    pub(crate) sources: Vec<(SourceId, PathBuf, SourceCoverage)>,
    pub(crate) data: JobData,
    pub(crate) buckets: Range<usize>,
    pub(crate) shot: Option<ChartShot>,
}

/// The numbers of the chart.
pub(crate) enum JobData {
    /// The Events chart, with the text of its query if it has one.
    Events {
        frequency: EventFrequency,
        query: Option<String>,
    },
    /// The Metrics chart: each series is exported in a folder of its own.
    Metrics(Vec<SeriesJob>),
}

/// One series of the Metrics chart.
pub(crate) struct SeriesJob {
    pub(crate) name: String,
    pub(crate) unit: Option<Unit>,
    pub(crate) series: BucketSeries,
    pub(crate) counts: MetricCounts,
    /// The sources that are not in it, besides those not read at all.
    pub(crate) not_applied: Vec<SourceId>,
}

impl ExportJob {
    /// Makes the picture and writes everything; the error in words.
    pub(crate) fn run(self, cancel: &CancellationToken) -> Result<ExportOutcome, String> {
        let png = match &self.shot {
            Some(shot) => Some(encode(shot.width, shot.height, &shot.rgba)?),
            None => None,
        };
        let picture = png
            .as_deref()
            .zip(self.shot.as_ref())
            .map(|(png, shot)| ChartPicture {
                png,
                drawn: &shot.drawn,
            });
        let sources = |left_out: &[SourceId]| -> Vec<ChartSource<'_>> {
            self.sources
                .iter()
                .map(|(id, path, coverage)| ChartSource {
                    id: *id,
                    path,
                    coverage: if left_out.contains(id) {
                        SourceCoverage::Failed
                    } else {
                        *coverage
                    },
                })
                .collect()
        };
        let buckets = Some(self.buckets.clone());
        let outcome = match &self.data {
            JobData::Events { frequency, query } => {
                let names: Vec<&str> = query.iter().map(String::as_str).collect();
                let sources = sources(&[]);
                let export = ChartExport {
                    title: "Events",
                    sources: &sources,
                    data: ChartData::EventFrequency {
                        frequency,
                        query_names: &names,
                    },
                    buckets,
                    picture,
                };
                export_chart_data(&self.destination, &export, cancel)
            }
            JobData::Metrics(series) => {
                let quantiles: Vec<Quantile> = MetricLine::ALL
                    .iter()
                    .filter_map(|line| line.quantile())
                    .collect();
                let sources: Vec<_> = series.iter().map(|one| sources(&one.not_applied)).collect();
                let exports: Vec<_> = series
                    .iter()
                    .zip(&sources)
                    .map(|(one, sources)| ChartExport {
                        title: &one.name,
                        sources,
                        data: ChartData::MetricSeries {
                            metric: &one.name,
                            unit: one.unit,
                            series: &one.series,
                            quantiles: &quantiles,
                            counts: one.counts,
                        },
                        buckets: buckets.clone(),
                        picture,
                    })
                    .collect();
                export_charts(&self.destination, &exports, cancel)
            }
        };
        outcome.map_err(|error| error.to_string())
    }
}
