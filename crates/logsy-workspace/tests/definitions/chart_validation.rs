use std::time::Duration;

use logsy_analytics::{MetricError, MetricSourceSpec, MetricSpec, Quantile};
use logsy_parser::RegexLimits;
use logsy_workspace::{
    ChartAggregation, ChartConfiguration, ChartConfigurationProblem, MAX_CHART_CONFIGURATION_LEN,
    MAX_CHART_QUANTILES,
};

use crate::support::{aggregation, capture_metric, configuration, field_metric, must, parse};

/// A valid text with the line starting with `key` replaced by `line`, or
/// removed when `line` is empty.
fn with(key: &str, line: &str) -> String {
    let text = configuration(capture_metric(), aggregation(0.01, &[0.5, 0.95])).to_text();
    let changed: Vec<_> = text
        .lines()
        .map(|old| if old.starts_with(key) { line } else { old })
        .collect();
    let changed = changed.join("\n") + "\n";
    assert_ne!(changed, text, "{key} is not in the text");
    changed
}

#[test]
fn the_version_is_checked_before_the_keys() {
    let text = with("schema_version", "schema_version = 2\nbrand_new = 1");
    let error = parse(&text).expect_err("newer");
    assert_eq!(
        error.location().map(|at| at.key.as_str()),
        Some("schema_version")
    );
    assert!(error.to_string().contains("newer"), "{error}");
}

#[test]
fn no_default_is_filled_in_for_a_missing_setting() {
    for key in [
        "bucket_width_ms",
        "max_buckets",
        "relative_accuracy",
        "max_sketch_bins",
        "quantiles",
    ] {
        let error = parse(&with(key, "")).expect_err(key);
        assert_eq!(
            error.location().map(|at| at.key.clone()),
            Some(format!("aggregation.{key}")),
            "{error}"
        );
        assert!(error.to_string().contains("missing"), "{error}");
    }
    let text = with("type", "");
    let error = parse(&text).expect_err("a capture needs its type");
    assert!(
        matches!(
            error.problem(),
            Some(ChartConfigurationProblem::Metric(MetricError::MissingType))
        ),
        "{error}"
    );
}

#[test]
fn an_invalid_value_is_refused_with_its_key_and_line_never_replaced() {
    for (key, line, path, at, word) in [
        (
            "bucket_width_ms",
            "bucket_width_ms = 0",
            "aggregation.bucket_width_ms",
            12,
            "width",
        ),
        (
            "bucket_width_ms",
            "bucket_width_ms = -5",
            "aggregation.bucket_width_ms",
            12,
            "width",
        ),
        (
            "bucket_width_ms",
            "bucket_width_ms = 31622400001",
            "aggregation.bucket_width_ms",
            12,
            "width",
        ),
        (
            "bucket_width_ms",
            "bucket_width_ms = 1.5",
            "aggregation.bucket_width_ms",
            12,
            "integer",
        ),
        (
            "max_buckets",
            "max_buckets = 0",
            "aggregation.max_buckets",
            13,
            "bucket count",
        ),
        (
            "max_buckets",
            "max_buckets = 1000001",
            "aggregation.max_buckets",
            13,
            "bucket count",
        ),
        (
            "relative_accuracy",
            "relative_accuracy = 0.5",
            "aggregation.relative_accuracy",
            14,
            "accuracy",
        ),
        (
            "relative_accuracy",
            "relative_accuracy = nan",
            "aggregation.relative_accuracy",
            14,
            "accuracy",
        ),
        (
            "relative_accuracy",
            "relative_accuracy = 1",
            "aggregation.relative_accuracy",
            14,
            "float",
        ),
        (
            "max_sketch_bins",
            "max_sketch_bins = 1",
            "aggregation.max_sketch_bins",
            15,
            "bins",
        ),
        (
            "quantiles",
            "quantiles = [0.5, 1.5]",
            "aggregation.quantiles[1]",
            16,
            "between 0 and 1",
        ),
        (
            "quantiles",
            "quantiles = [0.5, \"p95\"]",
            "aggregation.quantiles[1]",
            16,
            "float",
        ),
        (
            "quantiles",
            "quantiles = 0.5",
            "aggregation.quantiles",
            16,
            "array",
        ),
        (
            "quantiles",
            "quantile = [0.5]",
            "aggregation.quantile",
            16,
            "unknown key",
        ),
        (
            "pattern",
            "pattern = \"(\"",
            "metric.pattern",
            6,
            "not valid",
        ),
        ("group", "group = \"other\"", "metric.pattern", 6, "other"),
        (
            "type",
            "type = \"number\"",
            "metric.type",
            8,
            "integer, float",
        ),
        ("unit", "unit = \"parsecs\"", "metric.unit", 9, "parsecs"),
        (
            "name = \"queue",
            "name = \"Queue\"",
            "metric.name",
            5,
            "lowercase",
        ),
        ("name = \"Queue", "name = \"\"", "name", 2, "empty"),
        ("unit", "field = \"depth\"", "metric", 4, "either"),
        ("[metric]", "[metrics]", "metrics", 4, "unknown key"),
    ] {
        let error = parse(&with(key, line)).expect_err(line);
        let location = must(error.location().ok_or(format!("no location: {error}")));
        assert_eq!(location.key, path, "{line}: {error}");
        assert_eq!(location.at.map(|at| at.line), Some(at), "{line}: {error}");
        assert!(error.to_string().contains(word), "{word:?} not in {error}");
    }
}

#[test]
fn a_pattern_without_its_group_key_is_incomplete() {
    for key in ["pattern", "group"] {
        let error = parse(&with(key, "")).expect_err(key);
        assert!(error.to_string().contains("either"), "{error}");
    }
}

#[test]
fn a_configuration_made_in_the_application_is_checked_the_same_way() {
    let limits = RegexLimits::default();
    let new = |metric: MetricSpec, aggregation: ChartAggregation| {
        let error = ChartConfiguration::new("x", metric, aggregation, &limits)
            .expect_err("must be refused");
        error.location().map(|at| at.key.clone())
    };
    let good = || aggregation(0.01, &[0.5]);
    for (field, key) in [("", "metric.field"), ("Elapsed", "metric.field")] {
        let metric = MetricSpec {
            source: MetricSourceSpec::Field {
                name: field.to_owned(),
            },
            ..field_metric()
        };
        assert_eq!(new(metric, good()).as_deref(), Some(key));
    }
    for width in [
        Duration::ZERO,
        Duration::from_micros(1_500),
        Duration::from_secs(400 * 86_400),
    ] {
        let aggregation = ChartAggregation {
            bucket_width: width,
            ..good()
        };
        assert_eq!(
            new(field_metric(), aggregation).as_deref(),
            Some("aggregation.bucket_width_ms"),
            "{width:?}"
        );
    }
    let median = must(Quantile::new(0.5));
    let with_quantiles = |count| ChartAggregation {
        quantiles: vec![median; count],
        ..good()
    };
    assert_eq!(
        new(field_metric(), with_quantiles(MAX_CHART_QUANTILES + 1)).as_deref(),
        Some("aggregation.quantiles")
    );
    let most = configuration(field_metric(), with_quantiles(MAX_CHART_QUANTILES));
    assert_eq!(must(parse(&most.to_text())), most);
}

#[test]
fn patterns_compile_within_the_callers_limits() {
    let text = with("pattern", "pattern = '(?<depth>\\d)\\w{50}'");
    assert!(parse(&text).is_ok());
    let small = must(RegexLimits::new(1024, 1024));
    assert!(ChartConfiguration::parse(&text, &small).is_err());
}

#[test]
fn a_configuration_whose_text_could_not_be_read_back_is_refused_when_made() {
    let metric = |len: usize| MetricSpec {
        source: MetricSourceSpec::Capture {
            pattern: format!("{}(?<depth>\\d+)", "a".repeat(len)),
            group: "depth".to_owned(),
        },
        ..capture_metric()
    };
    let new = |len| {
        ChartConfiguration::new(
            "x",
            metric(len),
            aggregation(0.01, &[]),
            &RegexLimits::default(),
        )
    };
    assert!(parse(&must(new(1_000)).to_text()).is_ok());
    let error = new(MAX_CHART_CONFIGURATION_LEN).expect_err("too large");
    assert!(error.to_string().contains("limit"), "{error}");
}

#[test]
fn configurations_that_differ_in_anything_are_not_equal() {
    let original = configuration(capture_metric(), aggregation(0.01, &[0.5]));
    let mut narrower = aggregation(0.01, &[0.5]);
    narrower.bucket_width = Duration::from_secs(59);
    for other in [
        configuration(field_metric(), aggregation(0.01, &[0.5])),
        configuration(capture_metric(), aggregation(0.02, &[0.5])),
        configuration(capture_metric(), aggregation(0.01, &[0.6])),
        configuration(capture_metric(), narrower),
    ] {
        assert_ne!(other, original);
    }
}
