use std::fmt;

use crate::{BenchError, Measurements};

/// What one workload measured: named facts (parameters and ground truth such
/// as the number of lines) and named metrics.
///
/// Displayed as one `name=value` line per fact and one
/// `name min=… median=… p95=… max=… n=…` line per metric.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    facts: Vec<(&'static str, String)>,
    metrics: Vec<(&'static str, Measurements)>,
}

impl Report {
    pub(crate) fn new(workload: &'static str) -> Self {
        let mut report = Self::default();
        report.add_fact("workload", workload);
        report
    }

    pub(crate) fn add_fact(&mut self, name: &'static str, value: impl ToString) {
        self.facts.push((name, value.to_string()));
    }

    pub(crate) fn add_metric(
        &mut self,
        name: &'static str,
        values: Vec<f64>,
    ) -> Result<(), BenchError> {
        self.metrics.push((name, Measurements::new(values)?));
        Ok(())
    }

    /// The value of the fact `name`.
    pub fn fact(&self, name: &str) -> Option<&str> {
        self.facts
            .iter()
            .find(|(fact, _)| *fact == name)
            .map(|(_, value)| value.as_str())
    }

    /// The measurements of the metric `name`.
    pub fn measurements(&self, name: &str) -> Option<&Measurements> {
        self.metrics
            .iter()
            .find(|(metric, _)| *metric == name)
            .map(|(_, measured)| measured)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, value) in &self.facts {
            writeln!(formatter, "{name}={value}")?;
        }
        for (name, measured) in &self.metrics {
            writeln!(
                formatter,
                "{name} min={:.3} median={:.3} p95={:.3} max={:.3} n={}",
                measured.min(),
                measured.median(),
                measured.p95(),
                measured.max(),
                measured.count()
            )?;
        }
        Ok(())
    }
}
