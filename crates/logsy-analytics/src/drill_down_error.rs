use std::error::Error;
use std::fmt;

use logsy_model::SourceId;
use logsy_parser::{EventReadError, SourceChange};

use crate::{MAX_DRILL_DOWN_CAP, MetricSourceError};

/// Why the records behind part of a chart could not be found.
#[derive(Debug)]
#[non_exhaustive]
pub enum DrillDownError {
    /// Reading a source's events failed.
    Read {
        /// The source.
        source: SourceId,
        /// Why.
        error: EventReadError,
    },
    /// Reading the metric from a source failed.
    Metric {
        /// The source.
        source: SourceId,
        /// Why.
        error: MetricSourceError,
    },
    /// The source of a sample is not what it was when the chart was made.
    SourceChanged {
        /// The source.
        source: SourceId,
        /// How.
        change: SourceChange,
    },
    /// The cap is outside `1..=MAX_DRILL_DOWN_CAP`.
    InvalidCap {
        /// The requested cap.
        requested: usize,
    },
}

impl fmt::Display for DrillDownError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { source, error } => {
                write!(formatter, "source {}: {error}", source.get())
            }
            Self::Metric { source, error } => {
                write!(formatter, "source {}: {error}", source.get())
            }
            Self::SourceChanged { source, change } => write!(
                formatter,
                "source {} changed since the chart was made ({change}): make the chart again",
                source.get(),
            ),
            Self::InvalidCap { requested } => write!(
                formatter,
                "invalid limit of {requested} records: it must be between 1 and \
                 {MAX_DRILL_DOWN_CAP}"
            ),
        }
    }
}

impl Error for DrillDownError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { error, .. } => Some(error),
            Self::Metric { error, .. } => Some(error),
            Self::SourceChanged { .. } | Self::InvalidCap { .. } => None,
        }
    }
}
