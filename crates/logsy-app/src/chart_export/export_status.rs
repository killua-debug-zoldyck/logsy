//! How far the export of a chart is.

use std::path::{Path, PathBuf};

use super::ExportedChart;

/// How far it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChartExportStage {
    /// A task writes it.
    Exporting,
    /// Every file was written and the export marked complete.
    Exported {
        /// The rows of numbers written, over every series.
        rows: u64,
    },
    /// The user stopped it. What was written is kept, not marked complete.
    Cancelled,
    /// It was not started, or stopped, for this reason.
    Failed(String),
}

/// The last export of a chart: where to, and how far it is.
#[derive(Clone, Debug)]
pub struct ChartExportStatus {
    pub(crate) chart: ExportedChart,
    pub(crate) destination: PathBuf,
    pub(crate) stage: ChartExportStage,
}

impl ChartExportStatus {
    /// The chart it exports.
    pub fn chart(&self) -> ExportedChart {
        self.chart
    }

    /// The folder it writes.
    pub fn destination(&self) -> &Path {
        &self.destination
    }

    /// How far it is.
    pub fn stage(&self) -> &ChartExportStage {
        &self.stage
    }
}
