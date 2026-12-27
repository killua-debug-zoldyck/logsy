//! Why a metric of the form cannot be used, and which of its inputs says
//! so, for the form to show the error beside it.

use logsy_analytics::{MetricError, MetricSourceSpec, MetricSpec};
use logsy_parser::CaptureError;

/// An input of the form that defines one metric.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricInput {
    /// The metric's name.
    Name,
    /// The profile field it is read from.
    Field,
    /// The regular expression it is captured with.
    Pattern,
    /// The name of the capture group.
    Group,
    /// `integer` or `float`.
    Type,
    /// The unit.
    Unit,
}

/// A metric that was refused, before anything was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesProblem {
    /// Its place among the series, from 0.
    pub series: usize,
    /// The input that caused it.
    pub input: MetricInput,
    /// What is wrong and how to fix it.
    pub message: String,
}

impl SeriesProblem {
    /// Why `spec`, series `series`, was refused with `error`.
    pub(crate) fn of(series: usize, spec: &MetricSpec, error: &MetricError) -> Self {
        let input = match error {
            // The metric's name is checked before the field's.
            MetricError::InvalidName { name } if *name == spec.name => MetricInput::Name,
            MetricError::InvalidName { .. }
            | MetricError::UnknownField { .. }
            | MetricError::FieldNotNumeric { .. } => MetricInput::Field,
            MetricError::MissingType
            | MetricError::UnknownType { .. }
            | MetricError::NonNumericType
            | MetricError::TypeMismatch { .. } => MetricInput::Type,
            MetricError::UnknownUnit { .. } | MetricError::UnitMismatch { .. } => MetricInput::Unit,
            MetricError::Capture(CaptureError::MissingCapture { .. }) => MetricInput::Group,
            MetricError::Capture(_) => MetricInput::Pattern,
            // A new kind of error is shown beside where values come from.
            _ => match spec.source {
                MetricSourceSpec::Field { .. } => MetricInput::Field,
                MetricSourceSpec::Capture { .. } => MetricInput::Pattern,
            },
        };
        Self {
            series,
            input,
            message: error.to_string(),
        }
    }
}
