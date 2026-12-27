//! Shared helpers for saved definition tests.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use logsy_analytics::{AggregationLimits, MetricSourceSpec, MetricSpec, Quantile};
use logsy_parser::RegexLimits;
use logsy_workspace::{ChartAggregation, ChartConfiguration, ChartConfigurationError};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-definitions-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn capture_metric() -> MetricSpec {
    MetricSpec {
        name: "queue_depth".to_owned(),
        source: MetricSourceSpec::Capture {
            pattern: r"QueueDepth=(?<depth>\d+)".to_owned(),
            group: "depth".to_owned(),
        },
        value_type: Some("integer".to_owned()),
        unit: Some("count".to_owned()),
    }
}

pub fn field_metric() -> MetricSpec {
    MetricSpec {
        name: "latency".to_owned(),
        source: MetricSourceSpec::Field {
            name: "elapsed".to_owned(),
        },
        value_type: None,
        unit: None,
    }
}

pub fn aggregation(accuracy: f64, quantiles: &[f64]) -> ChartAggregation {
    ChartAggregation {
        bucket_width: Duration::from_secs(60),
        limits: must(AggregationLimits::new(500, accuracy, 2048)),
        quantiles: quantiles
            .iter()
            .map(|&value| must(Quantile::new(value)))
            .collect(),
    }
}

pub fn configuration(metric: MetricSpec, aggregation: ChartAggregation) -> ChartConfiguration {
    must(ChartConfiguration::new(
        "Queue depth per minute",
        metric,
        aggregation,
        &RegexLimits::default(),
    ))
}

pub fn parse(text: &str) -> Result<ChartConfiguration, ChartConfigurationError> {
    ChartConfiguration::parse(text, &RegexLimits::default())
}
