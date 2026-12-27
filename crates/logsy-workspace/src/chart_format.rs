//! The text format of chart configurations, documented in
//! `docs/how-it-works/file-formats.html`, "Chart configurations".

use std::ops::Range;
use std::time::Duration;

use logsy_analytics::{
    AggregationError, AggregationLimits, MetricSourceSpec, MetricSpec, Quantile,
};
use logsy_document::{
    DocumentError, DocumentWriter, KeyLocation, Located, SCHEMA_VERSION_KEY, Section, read_document,
};
use logsy_parser::RegexLimits;

use crate::chart_configuration::{
    AGGREGATION, BUCKET_WIDTH_MS, ChartPlace, FIELD, METRIC, NAME, PATTERN, QUANTILES, UNIT,
    VALUE_TYPE, whole_millis,
};
use crate::{
    CHART_CONFIGURATION_SCHEMA_VERSION, ChartAggregation, ChartConfiguration,
    ChartConfigurationError, ChartConfigurationProblem, DefinitionError,
    MAX_CHART_CONFIGURATION_LEN,
};

const GROUP: &str = "group";
const MAX_BUCKETS: &str = "max_buckets";
const RELATIVE_ACCURACY: &str = "relative_accuracy";
const MAX_SKETCH_BINS: &str = "max_sketch_bins";

pub(crate) fn parse_chart_configuration(
    text: &str,
    limits: &RegexLimits,
) -> Result<ChartConfiguration, ChartConfigurationError> {
    read_document(
        text,
        MAX_CHART_CONFIGURATION_LEN,
        CHART_CONFIGURATION_SCHEMA_VERSION,
        |root| map_chart(root, limits),
    )
}

fn map_chart(
    root: &Section<'_, '_>,
    limits: &RegexLimits,
) -> Result<ChartConfiguration, ChartConfigurationError> {
    root.reject_unknown_keys(&[SCHEMA_VERSION_KEY, NAME, METRIC, AGGREGATION])?;
    let name = root.required_string(NAME)?;
    let metric = root.required_table(METRIC)?;
    let aggregation = root.required_table(AGGREGATION)?;
    let spec = map_metric(&metric)?;
    let settings = map_aggregation(&aggregation)?;
    ChartConfiguration::checked(name.value, spec, settings, limits, |place| match place {
        ChartPlace::Name => root.locate(NAME, Some(name.span.clone())),
        ChartPlace::Metric(key) => locate_value(&metric, key),
        ChartPlace::Aggregation(key) => locate_value(&aggregation, key),
    })
}

/// Where the value of `key` was written.
fn locate_value(section: &Section<'_, '_>, key: &str) -> KeyLocation {
    section.locate(key, section.value_span(key))
}

fn map_metric(section: &Section<'_, '_>) -> Result<MetricSpec, ChartConfigurationError> {
    section.reject_unknown_keys(&[NAME, FIELD, PATTERN, GROUP, VALUE_TYPE, UNIT])?;
    let text = |key| -> Result<Option<String>, DocumentError> {
        Ok(section.string(key)?.map(|text| text.value.to_owned()))
    };
    let source = match (text(FIELD)?, text(PATTERN)?, text(GROUP)?) {
        (Some(name), None, None) => MetricSourceSpec::Field { name },
        (None, Some(pattern), Some(group)) => MetricSourceSpec::Capture { pattern, group },
        _ => {
            return Err(DefinitionError::Invalid {
                location: section.location(),
                problem: ChartConfigurationProblem::NotOneSource,
            });
        }
    };
    Ok(MetricSpec {
        name: section.required_string(NAME)?.value.to_owned(),
        source,
        value_type: text(VALUE_TYPE)?,
        unit: text(UNIT)?,
    })
}

/// Every setting is required: a default could differ from the one in force
/// when the chart was saved.
fn map_aggregation(section: &Section<'_, '_>) -> Result<ChartAggregation, ChartConfigurationError> {
    section.reject_unknown_keys(&[
        BUCKET_WIDTH_MS,
        MAX_BUCKETS,
        RELATIVE_ACCURACY,
        MAX_SKETCH_BINS,
        QUANTILES,
    ])?;
    let width = section.required_integer(BUCKET_WIDTH_MS)?;
    let max_buckets = section.required_integer(MAX_BUCKETS)?;
    let accuracy = section.required_float(RELATIVE_ACCURACY)?;
    let max_bins = section.required_integer(MAX_SKETCH_BINS)?;

    // Each limit is checked with the defaults of the others, to say which one
    // is refused.
    let defaults = AggregationLimits::default();
    let refused =
        |key: &str, span: &Range<usize>, error: AggregationError| DefinitionError::Invalid {
            location: section.locate(key, Some(span.clone())),
            problem: ChartConfigurationProblem::Aggregation(error),
        };
    let buckets = count(&max_buckets);
    AggregationLimits::new(
        buckets,
        defaults.relative_accuracy(),
        defaults.max_sketch_bins(),
    )
    .map_err(|error| refused(MAX_BUCKETS, &max_buckets.span, error))?;
    AggregationLimits::new(buckets, accuracy.value, defaults.max_sketch_bins())
        .map_err(|error| refused(RELATIVE_ACCURACY, &accuracy.span, error))?;
    let limits = AggregationLimits::new(buckets, accuracy.value, count(&max_bins))
        .map_err(|error| refused(MAX_SKETCH_BINS, &max_bins.span, error))?;

    let quantiles = section.required_floats(QUANTILES)?.value;
    let quantiles = quantiles.iter().enumerate().map(|(index, quantile)| {
        Quantile::new(quantile.value)
            .map_err(|error| refused(&format!("{QUANTILES}[{index}]"), &quantile.span, error))
    });
    Ok(ChartAggregation {
        // A negative width is as unusable as zero, which the engine refuses.
        bucket_width: Duration::from_millis(u64::try_from(width.value).unwrap_or(0)),
        limits,
        quantiles: quantiles.collect::<Result<_, _>>()?,
    })
}

/// A count as the engine takes it. One that does not fit, or is negative,
/// becomes zero, which the engine refuses as well.
fn count(value: &Located<i64>) -> usize {
    usize::try_from(value.value).unwrap_or(0)
}

pub(crate) fn write_chart_configuration(chart: &ChartConfiguration) -> String {
    let mut document = DocumentWriter::new(CHART_CONFIGURATION_SCHEMA_VERSION);
    document.string(NAME, chart.name());

    let spec = chart.metric_spec();
    document.table(METRIC);
    document.string(NAME, &spec.name);
    match &spec.source {
        MetricSourceSpec::Field { name } => document.string(FIELD, name),
        MetricSourceSpec::Capture { pattern, group } => {
            document.string(PATTERN, pattern);
            document.string(GROUP, group);
        }
    }
    // Left out where the profile's field decides, and only there.
    for (key, value) in [(VALUE_TYPE, &spec.value_type), (UNIT, &spec.unit)] {
        if let Some(value) = value {
            document.string(key, value);
        }
    }

    let aggregation = chart.aggregation();
    let limits = &aggregation.limits;
    let quantiles: Vec<_> = aggregation.quantiles.iter().map(|q| q.value()).collect();
    document.table(AGGREGATION);
    document.integer(
        BUCKET_WIDTH_MS,
        integer(whole_millis(aggregation.bucket_width)),
    );
    document.integer(MAX_BUCKETS, integer(limits.max_buckets() as u64));
    document.float(RELATIVE_ACCURACY, limits.relative_accuracy());
    document.integer(MAX_SKETCH_BINS, integer(limits.max_sketch_bins() as u64));
    document.floats(QUANTILES, &quantiles);
    document.finish()
}

/// TOML integers are signed; every value the engine accepts is far below the
/// bound.
fn integer(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
