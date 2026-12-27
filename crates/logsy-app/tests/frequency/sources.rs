//! Which sources are counted, and a query that cannot be used.

use logsy_app::{FrequencyChoice, FrequencyStage, LeftOutReason, ReadingChoice, ReadingProblem};

use crate::support::{Bench, forty_minutes_for, some, text_in_utc, text_line};

#[test]
fn a_source_without_profile_is_left_out() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    let plain = bench.log(
        "plain.log",
        &text_line(2, "INFO", "y"),
        ReadingChoice::default(),
    );
    bench.count_with(forty_minutes_for(None));
    let counted = bench.counted();
    let [left] = counted.left_out() else {
        panic!("{:?}", counted.left_out());
    };
    assert_eq!(left.source, plain);
    assert_eq!(left.label, "plain.log");
    assert!(matches!(
        left.reason,
        LeftOutReason::Reading(ReadingProblem::NotChosen)
    ));
    assert_eq!(some(counted.values(0..240)).total, 1);
}

#[test]
fn the_source_choice_limits_the_count() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    let b = bench.log("b.log", &text_line(2, "INFO", "y").repeat(3), text_in_utc());
    bench.count_with(FrequencyChoice {
        sources: Some([b].into()),
        ..forty_minutes_for(None)
    });
    let counted = bench.counted();
    assert_eq!(some(counted.values(0..240)).total, 3);
    // A source that is not chosen is not left out: it was not asked for.
    assert!(counted.left_out().is_empty());
}

#[test]
fn a_bad_regex_fails_with_the_reason() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    let mut choice = forty_minutes_for(Some("(unclosed"));
    if let Some(query) = &mut choice.query {
        query.is_regex = true;
    }
    bench.count_with(choice);
    let stage = bench.active().stage().clone();
    assert!(
        matches!(&stage, FrequencyStage::Failed(why) if why.contains("regex")),
        "{stage:?}"
    );
}

#[test]
fn an_empty_query_counts_none() {
    let mut bench = Bench::new();
    bench.log("a.log", &text_line(1, "INFO", "x"), text_in_utc());
    bench.count_with(forty_minutes_for(Some("")));
    let counted = bench.counted();
    assert!(!counted.has_query());
    assert_eq!(some(counted.values(0..1)).query, None);
    // A query that matches nothing counts zero.
    bench
        .bench()
        .set_frequency_choice(forty_minutes_for(Some("nowhere")));
    bench.wait_for_end();
    assert_eq!(some(bench.counted().values(0..1)).query, Some(0));
}
