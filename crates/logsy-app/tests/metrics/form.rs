//! A metric that cannot be used is refused before anything is read, and the
//! error names the series and the input that caused it.

use logsy_analytics::{MetricSourceSpec, MetricSpec};
use logsy_app::{MetricInput, MetricsStage, SeriesProblem};

use crate::metric_support::{
    MetricsBench, capture, field, forty_minutes_of, metric_line, timed_profile,
};
use crate::support::Bench;

/// What charting `series` as the second of two is refused for.
fn refused(series: MetricSpec) -> SeriesProblem {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    bench.chart(forty_minutes_of(vec![field("took", "took"), series]));
    match bench.metrics().stage() {
        MetricsStage::Invalid(problem) => problem.clone(),
        other => panic!("not refused: {other:?}"),
    }
}

fn assert_refused(series: MetricSpec, input: MetricInput, says: &str) {
    let problem = refused(series);
    assert_eq!(problem.series, 1);
    assert_eq!(problem.input, input, "{problem:?}");
    assert!(problem.message.contains(says), "{}", problem.message);
}

#[test]
fn each_error_is_beside_the_input_that_caused_it() {
    assert_refused(field("2 bad", "took"), MetricInput::Name, "2 bad");
    assert_refused(
        field("fine", "not a field"),
        MetricInput::Field,
        "not a field",
    );
    assert_refused(
        capture("fine", "took=(?<t>[0-9", "t", "integer"),
        MetricInput::Pattern,
        "",
    );
    assert_refused(
        capture("fine", "took=(?<t>[0-9]+)", "other", "integer"),
        MetricInput::Group,
        "other",
    );
    assert_refused(
        capture("fine", "took=(?<t>[0-9]+)", "t", "words"),
        MetricInput::Type,
        "words",
    );
    let mut missing_type = capture("fine", "took=(?<t>[0-9]+)", "t", "integer");
    missing_type.value_type = None;
    assert_refused(missing_type, MetricInput::Type, "");
    let mut text_type = capture("fine", "took=(?<t>[0-9]+)", "t", "integer");
    text_type.value_type = Some("string".to_owned());
    assert_refused(text_type, MetricInput::Type, "");
    let mut unit = field("fine", "took");
    unit.unit = Some("parsecs".to_owned());
    assert_refused(unit, MetricInput::Unit, "parsecs");
}

#[test]
fn the_same_text_as_name_and_field_is_the_name_s_error() {
    let problem = refused(MetricSpec {
        name: "x y".to_owned(),
        source: MetricSourceSpec::Field {
            name: "x y".to_owned(),
        },
        value_type: None,
        unit: None,
    });
    assert_eq!(problem.input, MetricInput::Name);
}

#[test]
fn at_most_six_series_are_charted() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    let series = |count| (0..count).map(|index| field(&format!("m{index}"), "took"));
    bench.chart(forty_minutes_of(series(6).collect()));
    assert_eq!(bench.read().series().len(), 6);
    bench.chart(forty_minutes_of(series(7).collect()));
    let MetricsStage::Failed(why) = bench.metrics().stage() else {
        panic!("not refused: {:?}", bench.metrics().stage());
    };
    assert!(why.contains("at most 6"), "{why}");
}

#[test]
fn without_a_metric_nothing_is_read() {
    let mut bench = Bench::new();
    bench.log("a.log", &metric_line(1, "took=1ms"), timed_profile());
    let tab = crate::support::must(bench.bench().open_metrics());
    bench.frames_for_a_while();
    assert_eq!(bench.metrics().stage(), &MetricsStage::Waiting);
    assert_eq!(bench.metrics().tab(), tab);
}
