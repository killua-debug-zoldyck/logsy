use std::path::Path;
use std::time::Duration;

use logsy_analytics::{
    AggregationLimits, MetricDefinition, MetricError, MetricSpec, Quantile, TimeBuckets,
};
use logsy_document::{DocumentErrorKind, KeyLocation};
use logsy_parser::{RegexLimits, UtcTimestamp, is_valid_field_name};

use crate::chart_format::{parse_chart_configuration, write_chart_configuration};
use crate::document_file::{read_document_file, write_document_file};
use crate::document_name::name_problem;
use crate::{ChartConfigurationProblem, DefinitionError, DocumentKind, IfPresent, Workspace};

/// The chart configuration schema version this Logsy reads and writes.
pub const CHART_CONFIGURATION_SCHEMA_VERSION: u32 = 1;

/// Largest chart configuration text, in bytes.
pub const MAX_CHART_CONFIGURATION_LEN: usize = 64 * 1024;

/// Most quantiles in one chart configuration: far more lines than a chart
/// can show.
pub const MAX_CHART_QUANTILES: usize = 32;

/// Why a chart configuration could not be used or saved.
pub type ChartConfigurationError = DefinitionError<ChartConfigurationProblem>;

/// How a chart's metric is aggregated over time: everything that decides its
/// numbers except the sources and the time range.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartAggregation {
    /// The width of each time bucket, in whole milliseconds.
    pub bucket_width: Duration,
    /// The engine's limits, the accuracy of quantiles among them.
    pub limits: AggregationLimits,
    /// The quantiles to draw, in order.
    pub quantiles: Vec<Quantile>,
}

/// A saved chart: a name, a metric definition and its aggregation
/// settings.
///
/// A value of this type is always valid: `logsy-analytics` validated every
/// part, so a configuration that loads computes exactly what it did when it
/// was saved. Every aggregation setting is explicit; none is a default that
/// could change between versions.
#[derive(Clone, Debug)]
pub struct ChartConfiguration {
    name: String,
    spec: MetricSpec,
    metric: MetricDefinition,
    aggregation: ChartAggregation,
}

/// Equal definitions: the same name, metric as written and settings.
impl PartialEq for ChartConfiguration {
    fn eq(&self, other: &Self) -> bool {
        // The compiled metric follows from the spec.
        (&self.name, &self.spec, &self.aggregation)
            == (&other.name, &other.spec, &other.aggregation)
    }
}

impl ChartConfiguration {
    /// A configuration named `name`, compiling the metric within `limits`.
    ///
    /// # Errors
    ///
    /// Returns [`ChartConfigurationError::Invalid`], naming the key, for an
    /// unusable name, a metric that [`MetricDefinition::new`] refuses, a
    /// bucket width that the engine refuses or that is not in whole
    /// milliseconds, more than [`MAX_CHART_QUANTILES`] quantiles, or a text
    /// above [`MAX_CHART_CONFIGURATION_LEN`], which could not be read back.
    pub fn new(
        name: &str,
        metric: MetricSpec,
        aggregation: ChartAggregation,
        limits: &RegexLimits,
    ) -> Result<Self, ChartConfigurationError> {
        Self::checked(name, metric, aggregation, limits, |place| KeyLocation {
            key: place.path(),
            at: None,
        })
    }

    /// Validates the parts, locating a problem with `locate`.
    pub(crate) fn checked(
        name: &str,
        spec: MetricSpec,
        aggregation: ChartAggregation,
        limits: &RegexLimits,
        locate: impl Fn(ChartPlace) -> KeyLocation,
    ) -> Result<Self, ChartConfigurationError> {
        let invalid = |place, problem| DefinitionError::Invalid {
            location: locate(place),
            problem,
        };
        if let Some(reason) = name_problem(name) {
            return Err(invalid(
                ChartPlace::Name,
                ChartConfigurationProblem::Name { reason },
            ));
        }
        let metric = MetricDefinition::new(&spec, limits).map_err(|error| {
            invalid(
                ChartPlace::Metric(metric_key(&error, &spec)),
                ChartConfigurationProblem::Metric(error),
            )
        })?;
        check_width(aggregation.bucket_width, &aggregation.limits)
            .map_err(|problem| invalid(ChartPlace::Aggregation(BUCKET_WIDTH_MS), problem))?;
        let count = aggregation.quantiles.len();
        if count > MAX_CHART_QUANTILES {
            return Err(invalid(
                ChartPlace::Aggregation(QUANTILES),
                ChartConfigurationProblem::TooManyQuantiles { count },
            ));
        }
        let chart = Self {
            name: name.to_owned(),
            spec,
            metric,
            aggregation,
        };
        // What is saved or exported must be readable again.
        let len = chart.to_text().len();
        if len > MAX_CHART_CONFIGURATION_LEN {
            let kind = DocumentErrorKind::TooLarge {
                len,
                max: MAX_CHART_CONFIGURATION_LEN,
            };
            return Err(invalid(
                ChartPlace::Metric(PATTERN),
                ChartConfigurationProblem::Document(kind),
            ));
        }
        Ok(chart)
    }

    /// Reads a configuration's text, validating it as [`new`](Self::new)
    /// does.
    ///
    /// # Errors
    ///
    /// Returns [`ChartConfigurationError::Invalid`], with the key and line,
    /// for a text above [`MAX_CHART_CONFIGURATION_LEN`], invalid TOML,
    /// another schema version, an unknown or missing key, and the errors of
    /// [`new`](Self::new). No value is ever replaced by a default.
    pub fn parse(text: &str, limits: &RegexLimits) -> Result<Self, ChartConfigurationError> {
        parse_chart_configuration(text, limits)
    }

    /// The configuration's text. [`parse`](Self::parse) reads it back to an
    /// equal configuration, floats bit for bit.
    pub fn to_text(&self) -> String {
        write_chart_configuration(self)
    }

    /// The configuration's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The metric as it was written.
    pub fn metric_spec(&self) -> &MetricSpec {
        &self.spec
    }

    /// The validated metric, ready for `logsy-analytics`.
    pub fn metric(&self) -> &MetricDefinition {
        &self.metric
    }

    /// The aggregation settings.
    pub fn aggregation(&self) -> &ChartAggregation {
        &self.aggregation
    }
}

/// The text format's tables and keys that validation refers to.
pub(crate) const METRIC: &str = "metric";
pub(crate) const AGGREGATION: &str = "aggregation";
pub(crate) const NAME: &str = "name";
pub(crate) const FIELD: &str = "field";
pub(crate) const PATTERN: &str = "pattern";
pub(crate) const VALUE_TYPE: &str = "type";
pub(crate) const UNIT: &str = "unit";
pub(crate) const BUCKET_WIDTH_MS: &str = "bucket_width_ms";
pub(crate) const QUANTILES: &str = "quantiles";

/// The part of a configuration a problem is about, by key.
#[derive(Clone, Copy)]
pub(crate) enum ChartPlace {
    Name,
    Metric(&'static str),
    Aggregation(&'static str),
}

impl ChartPlace {
    fn path(self) -> String {
        match self {
            Self::Name => NAME.to_owned(),
            Self::Metric(key) => format!("{METRIC}.{key}"),
            Self::Aggregation(key) => format!("{AGGREGATION}.{key}"),
        }
    }
}

/// The key of the metric table that `error` is about.
fn metric_key(error: &MetricError, spec: &MetricSpec) -> &'static str {
    match error {
        // The metric's own name and the field's follow the same rule.
        MetricError::InvalidName { .. } if is_valid_field_name(&spec.name) => FIELD,
        MetricError::MissingType
        | MetricError::UnknownType { .. }
        | MetricError::NonNumericType => VALUE_TYPE,
        MetricError::UnknownUnit { .. } => UNIT,
        MetricError::Capture(_) => PATTERN,
        // The others come from resolving against a profile, not from here.
        _ => NAME,
    }
}

/// Asks the engine whether it takes buckets of `width`, over the shortest
/// possible range.
fn check_width(
    width: Duration,
    limits: &AggregationLimits,
) -> Result<(), ChartConfigurationProblem> {
    if let (Some(start), Some(end)) = (UtcTimestamp::from_unix(0, 0), UtcTimestamp::from_unix(0, 1))
    {
        TimeBuckets::new(start, end, width, limits)
            .map_err(ChartConfigurationProblem::Aggregation)?;
    }
    if width != Duration::from_millis(whole_millis(width)) {
        return Err(ChartConfigurationProblem::WidthNotWholeMilliseconds);
    }
    Ok(())
}

/// `width` in milliseconds, rounded down. The engine's widest bucket is far
/// below the limit of the type.
pub(crate) fn whole_millis(width: Duration) -> u64 {
    u64::try_from(width.as_millis()).unwrap_or(u64::MAX)
}

/// Reads and validates the chart configuration file at `path`.
///
/// # Errors
///
/// Returns [`ChartConfigurationError::File`] if the file cannot be read or is
/// not UTF-8 text, and the errors of [`ChartConfiguration::parse`].
pub fn import_chart_configuration(
    path: &Path,
    limits: &RegexLimits,
) -> Result<ChartConfiguration, ChartConfigurationError> {
    ChartConfiguration::parse(
        &read_document_file(path, MAX_CHART_CONFIGURATION_LEN)?,
        limits,
    )
}

/// Writes `chart` to a new file at `path`.
///
/// # Errors
///
/// Returns [`ChartConfigurationError::File`] if anything is at `path` (an
/// export never overwrites) or the file cannot be written.
pub fn export_chart_configuration(
    path: &Path,
    chart: &ChartConfiguration,
) -> Result<(), ChartConfigurationError> {
    Ok(write_document_file(path, &chart.to_text())?)
}

/// Saved chart configurations.
impl Workspace {
    /// Saves `chart` under its name.
    ///
    /// # Errors
    ///
    /// Returns [`ChartConfigurationError::Workspace`] with the errors of
    /// [`save_document`](Self::save_document).
    pub fn save_chart_configuration(
        &mut self,
        chart: &ChartConfiguration,
        if_present: IfPresent,
    ) -> Result<(), ChartConfigurationError> {
        Ok(self.save_document(
            DocumentKind::ChartConfiguration,
            chart.name(),
            &chart.to_text(),
            if_present,
        )?)
    }

    /// The saved chart configuration named `name`, validated again within
    /// `limits`, or `None` if there is none.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`document`](Self::document) and
    /// [`ChartConfiguration::parse`].
    pub fn chart_configuration(
        &self,
        name: &str,
        limits: &RegexLimits,
    ) -> Result<Option<ChartConfiguration>, ChartConfigurationError> {
        self.document(DocumentKind::ChartConfiguration, name)?
            .map(|text| ChartConfiguration::parse(&text, limits))
            .transpose()
    }
}
