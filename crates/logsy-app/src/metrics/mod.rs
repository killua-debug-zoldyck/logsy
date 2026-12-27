//! The Metrics chart, without drawing: the metrics read as series,
//! the task that reads them, how far it is, the values of a bucket, and how
//! the values of a series are distributed.

mod active_metrics;
mod charted_series;
mod distribution_bins;
mod distribution_read;
mod metric_line;
mod metrics_read;
mod metrics_shape;
mod metrics_view;
mod read_so_far;
mod series_distribution;
mod series_problem;

pub use active_metrics::{ActiveMetrics, MetricsStage};
pub use charted_series::ChartedSeries;
pub use metric_line::MetricLine;
pub use metrics_read::MAX_SERIES;
pub(crate) use metrics_read::{MetricsAnswer, MetricsProblem, MetricsRequest, run as read};
pub use metrics_shape::MetricsShape;
pub(crate) use metrics_view::as_float;
pub use series_distribution::SeriesDistribution;
pub use series_problem::{MetricInput, SeriesProblem};
