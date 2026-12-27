use std::error::Error;
use std::fmt;

use logsy_analytics::{AggregationError, MetricError};
use logsy_document::DocumentErrorKind;

use crate::MAX_CHART_QUANTILES;

/// What is wrong with a chart configuration.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ChartConfigurationProblem {
    /// The text is not a document of the chart configuration schema.
    Document(DocumentErrorKind),
    /// The name cannot be used.
    Name {
        /// Why, and what is acceptable.
        reason: &'static str,
    },
    /// The metric reads neither or both of a field and a pattern, or a
    /// pattern without its group.
    NotOneSource,
    /// The metric is not valid.
    Metric(MetricError),
    /// The engine refuses an aggregation setting.
    Aggregation(AggregationError),
    /// The bucket width cannot be written in whole milliseconds.
    WidthNotWholeMilliseconds,
    /// There are more quantiles than a chart configuration holds.
    TooManyQuantiles {
        /// The number of quantiles.
        count: usize,
    },
}

impl From<DocumentErrorKind> for ChartConfigurationProblem {
    fn from(kind: DocumentErrorKind) -> Self {
        Self::Document(kind)
    }
}

impl fmt::Display for ChartConfigurationProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(kind) => kind.fmt(formatter),
            Self::Name { reason } => formatter.write_str(reason),
            Self::NotOneSource => formatter.write_str(
                "say where the values come from: either `field`, or `pattern` together with \
                 `group`",
            ),
            Self::Metric(error) => error.fmt(formatter),
            Self::Aggregation(error) => error.fmt(formatter),
            Self::WidthNotWholeMilliseconds => {
                formatter.write_str("the bucket width must be a whole number of milliseconds")
            }
            Self::TooManyQuantiles { count } => write!(
                formatter,
                "the chart has {count} quantiles, above the limit of {MAX_CHART_QUANTILES}: \
                 remove some"
            ),
        }
    }
}

impl Error for ChartConfigurationProblem {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Metric(error) => Some(error),
            Self::Aggregation(error) => Some(error),
            Self::Document(_)
            | Self::Name { .. }
            | Self::NotOneSource
            | Self::WidthNotWholeMilliseconds
            | Self::TooManyQuantiles { .. } => None,
        }
    }
}
