//! Exporting the Events chart or the Metrics chart: its chosen
//! buckets or those in view, with a picture of it if one is given.
//! Its thread is its own, so that writing holds up no reading.

use std::path::PathBuf;
use std::sync::Arc;

use logsy_model::SourceId;
use logsy_workspace::{ExportOutcome, SourceCoverage};

use crate::chart_export::{ExportJob, JobData, SeriesJob, exported_buckets};
use crate::{
    ChartExportStage, ChartExportStatus, ChartShot, ChartStamp, ExportedChart, FailedSource,
    LeftOutSource, Orchestrator, OrchestratorConfig, OrchestratorError, SourceRead, TaskOutcome,
    UpdateKind, UpdateSignal, ViewId, Workbench,
};

/// One: an export is started only when none runs.
const WORKERS: usize = 1;
/// The one export.
const WAITING_TASKS: usize = 1;
/// Its answer.
const WAITING_ANSWERS: usize = 2;

const EXPORT: ViewId = ViewId::from_raw(0);

/// What the task answers with.
type ExportAnswer = Result<ExportOutcome, String>;

/// The last export and its thread.
pub(super) struct Exporting {
    tasks: Orchestrator<ExportAnswer>,
    current: Option<ChartExportStatus>,
}

impl Exporting {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

impl Workbench {
    /// The state of `chart` that an export of it now holds: its reading and
    /// the buckets chosen or in view. `None` without its
    /// numbers. Take it when a picture of the chart is asked for.
    pub fn chart_stamp(&self, chart: ExportedChart) -> Option<ChartStamp> {
        let (revision, selection, window) = match chart {
            ExportedChart::Events => {
                let active = self.counting.current.as_ref()?;
                active.frequency()?;
                (active.revision, active.selection(), active.window())
            }
            ExportedChart::Metrics => {
                let active = self.charting.current.as_ref()?;
                active.series().first()?;
                (active.revision, active.selection(), active.window())
            }
        };
        let buckets = exported_buckets(selection, window);
        (!buckets.is_empty()).then_some(ChartStamp {
            chart,
            revision,
            buckets,
        })
    }

    /// Exports `chart`, in a task, into the new folder `destination`: its
    /// numbers in the buckets chosen, or else in view, and `shot` if given,
    /// which must show the chart as it is now. Nothing is started while an
    /// export runs. [`chart_export`](Self::chart_export) says how it ends.
    pub fn export_chart(
        &mut self,
        chart: ExportedChart,
        destination: PathBuf,
        shot: Option<ChartShot>,
    ) {
        let running = self.exporting.current.as_ref();
        if running.is_some_and(|one| one.stage == ChartExportStage::Exporting) {
            return;
        }
        let stage = match self.export_job(chart, destination.clone(), shot) {
            Ok(job) => {
                let submitted = self.exporting.tasks.submit(EXPORT, move |context| {
                    TaskOutcome::Completed(job.run(context.cancellation_token()))
                });
                match submitted {
                    Ok(_) => ChartExportStage::Exporting,
                    Err(error) => ChartExportStage::Failed(error.to_string()),
                }
            }
            Err(why) => ChartExportStage::Failed(why),
        };
        self.exporting.current = Some(ChartExportStatus {
            chart,
            destination,
            stage,
        });
        self.signal.updated();
    }

    /// The last export of a chart.
    pub fn chart_export(&self) -> Option<&ChartExportStatus> {
        self.exporting.current.as_ref()
    }

    /// Stops the export. What it wrote is kept, without its mark of being
    /// complete.
    pub fn cancel_chart_export(&mut self) {
        let current = self.exporting.current.as_mut();
        if let Some(current) = current.filter(|one| one.stage == ChartExportStage::Exporting) {
            self.exporting.tasks.close_view(EXPORT);
            current.stage = ChartExportStage::Cancelled;
            self.signal.updated();
        }
    }

    /// Takes over how the export ended.
    pub(super) fn poll_chart_export(&mut self) {
        while let Some(update) = self.exporting.tasks.try_next_update() {
            let (UpdateKind::Finished(outcome), Some(current)) =
                (update.kind, self.exporting.current.as_mut())
            else {
                continue;
            };
            current.stage = match outcome {
                TaskOutcome::Completed(Ok(ExportOutcome::Completed(summary))) => {
                    ChartExportStage::Exported {
                        rows: summary.records,
                    }
                }
                TaskOutcome::Completed(Ok(ExportOutcome::Cancelled { .. }))
                | TaskOutcome::Cancelled => ChartExportStage::Cancelled,
                TaskOutcome::Completed(Err(why)) => ChartExportStage::Failed(why),
                TaskOutcome::Panicked => ChartExportStage::Failed(
                    "Logsy failed while it exported the chart; the console has the details"
                        .to_owned(),
                ),
            };
        }
    }

    /// What exporting `chart` writes, or why there is nothing to write.
    fn export_job(
        &self,
        chart: ExportedChart,
        destination: PathBuf,
        shot: Option<ChartShot>,
    ) -> Result<ExportJob, String> {
        let name = match chart {
            ExportedChart::Events => "the Events chart has no counts",
            ExportedChart::Metrics => "the Metrics chart has no series",
        };
        let Some(stamp) = self.chart_stamp(chart) else {
            return Err(format!("There is nothing to export: {name} yet"));
        };
        if shot.as_ref().is_some_and(|shot| shot.stamp != stamp) {
            return Err(
                "The chart changed before its picture was taken: export it again".to_owned(),
            );
        }
        let (data, read, failed, left_out) = match chart {
            ExportedChart::Events => {
                let counted = self
                    .counting
                    .current
                    .as_ref()
                    .and_then(|one| one.counted.as_ref());
                let counted = counted.ok_or("There is nothing to export")?;
                let frequency = counted
                    .frequency
                    .clone()
                    .ok_or("There is nothing to export")?;
                let data = JobData::Events {
                    frequency,
                    query: counted.query.clone(),
                };
                (data, &counted.read, &counted.failed, &counted.left_out)
            }
            ExportedChart::Metrics => {
                let charted = self
                    .charting
                    .current
                    .as_ref()
                    .and_then(|one| one.charted.as_ref());
                let charted = charted.ok_or("There is nothing to export")?;
                let series = charted.series.iter().map(|one| SeriesJob {
                    name: one.name.clone(),
                    unit: one.unit,
                    series: one.summary.clone(),
                    counts: one.counts,
                    not_applied: one.not_applied.iter().map(|left| left.source).collect(),
                });
                let data = JobData::Metrics(series.collect());
                (data, &charted.read, &charted.failed, &charted.left_out)
            }
        };
        Ok(ExportJob {
            destination,
            sources: self.export_sources(read, failed, left_out),
            data,
            buckets: stamp.buckets,
            shot,
        })
    }

    /// Every source the chart chose, with its path and how much of it is in
    /// the numbers.
    fn export_sources(
        &self,
        read: &[SourceRead],
        failed: &[FailedSource],
        left_out: &[LeftOutSource],
    ) -> Vec<(SourceId, PathBuf, SourceCoverage)> {
        let path = |source: SourceId, label: &str| {
            let open = self.session.source(source);
            open.map_or_else(|| PathBuf::from(label), |one| one.path().to_path_buf())
        };
        let read = read.iter().map(|one| {
            (
                one.source,
                path(one.source, &one.label),
                SourceCoverage::Complete,
            )
        });
        let failed = failed.iter().map(|one| {
            (
                one.source,
                path(one.source, &one.label),
                SourceCoverage::Failed,
            )
        });
        let left_out = left_out.iter().map(|one| {
            (
                one.source,
                path(one.source, &one.label),
                SourceCoverage::Failed,
            )
        });
        read.chain(failed).chain(left_out).collect()
    }
}
