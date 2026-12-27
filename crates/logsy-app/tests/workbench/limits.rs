//! What is not kept, not searched or not shown, and that it is said.

use logsy_app::Step::{Next, Previous};
use logsy_app::{
    MAX_RESULT_TEXT_BYTES, MIN_RESULT_TEXT_BYTES, ResultTextLimit, SearchLimits, SearchStage,
    StepNotice,
};
use logsy_model::ByteOffset;
use logsy_search::{ResultCap, SearchConfig};

use crate::support::{Bench, lines, must, some};

#[test]
fn matches_beyond_the_cap_are_counted_and_steps_say_so() {
    let limits = SearchLimits {
        cap: must(ResultCap::new(3)),
        ..SearchLimits::default()
    };
    let mut bench = Bench::showing_with(limits, lines(5_000, |line| line % 10 == 0));
    bench.search("hit");
    let totals = bench.totals();
    assert_eq!((totals.kept, totals.found), (3, 500));
    let notice = some(totals.notice).to_string();
    assert!(notice.contains("showing 3 of 500"), "{notice}");
    assert_eq!(bench.step(Previous), Some(10), "the last one is not known");
    assert_eq!(bench.active().notice(), Some(StepNotice::NoneEarlier));
    assert_eq!(bench.step(Next), Some(20));
    assert_eq!(bench.step(Next), Some(30));
    assert_eq!(bench.step(Next), Some(30));
    assert_eq!(bench.active().notice(), Some(StepNotice::NoneFurtherKnown));
}

#[test]
fn a_line_longer_than_the_search_limit_is_counted() {
    let limits = SearchLimits {
        reading: must(SearchConfig::new(1024, 100)),
        ..SearchLimits::default()
    };
    let text = format!("{}hit\nhit\n", "x".repeat(200));
    let mut bench = Bench::showing_with(limits, text);
    bench.search("hit");
    assert_eq!(bench.totals().found, 1);
    match bench.active().stage() {
        SearchStage::Complete(summary) => assert_eq!(summary.truncated_lines, 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_match_in_the_part_that_is_cut_off_is_reached_and_known_as_hidden() {
    let text = format!("first\nhit {}hit\nlast\n", "x".repeat(100_000));
    let mut bench = Bench::showing(text);
    bench.search("hit");
    assert!(!some(bench.bench().view()).hides_current_match());
    assert_eq!(bench.step(Next), Some(2));
    assert_eq!(bench.selected(), Some((100_010, 100_013)));
    let view = some(bench.bench().view());
    assert!(view.hides_current_match());
    assert!(view.rows.row(ByteOffset::new(6)).is_some());
}

#[test]
fn how_much_of_a_result_is_shown_is_validated() {
    for valid in [MIN_RESULT_TEXT_BYTES, MAX_RESULT_TEXT_BYTES] {
        assert_eq!(must(ResultTextLimit::new(valid)).get(), valid);
    }
    for invalid in [MIN_RESULT_TEXT_BYTES - 1, MAX_RESULT_TEXT_BYTES + 1] {
        let error = ResultTextLimit::new(invalid).expect_err("out of range");
        assert!(error.to_string().contains(&invalid.to_string()));
    }
}
