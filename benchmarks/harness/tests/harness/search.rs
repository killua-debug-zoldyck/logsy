use std::fs;

use logsy_bench::{SearchPattern, SearchWorkload, run_search};

use crate::support::{Dataset, fact, must, plan};

fn literal(text: &str) -> SearchPattern {
    SearchPattern::Literal(text.to_owned())
}

/// Occurrences of `needle` in the file, counted without Logsy.
fn occurrences(data: &Dataset, needle: &str) -> usize {
    String::from_utf8_lossy(&must(fs::read(data.path())))
        .matches(needle)
        .count()
}

#[test]
fn matches_equal_an_independent_count() {
    let data = Dataset::small();
    for (pattern, needle) in [
        (literal("ProcessingTime="), "ProcessingTime="),
        (literal("ERROR"), "ERROR"),
        (literal("no such text"), "no such text"),
    ] {
        let workload = SearchWorkload {
            patterns: vec![pattern],
            max_line_len: 1024 * 1024,
            ..SearchWorkload::default()
        };
        let report = must(run_search(data.path(), &workload, &plan(2)));
        assert_eq!(
            fact(&report, "matches"),
            occurrences(&data, needle).to_string()
        );
        assert_eq!(
            report
                .measurements("search_mib_per_s")
                .expect("metric")
                .count(),
            2
        );
    }
}

#[test]
fn a_regex_and_case_folding_are_applied() {
    let data = Dataset::small();
    let count = |pattern, ignore_case| {
        let workload = SearchWorkload {
            patterns: vec![pattern],
            ignore_case,
            ..SearchWorkload::default()
        };
        let report = must(run_search(data.path(), &workload, &plan(1)));
        must(fact(&report, "matches").parse::<usize>())
    };
    let errors = occurrences(&data, "ERROR");
    assert!(errors > 0);
    assert_eq!(
        count(SearchPattern::Regex("ERR[O]R".to_owned()), false),
        errors
    );
    assert_eq!(count(literal("processingtime="), false), 0);
    assert_eq!(
        count(literal("processingtime="), true),
        occurrences(&data, "ProcessingTime=")
    );
}

#[test]
fn several_patterns_run_as_one_query() {
    let data = Dataset::small();
    let workload = SearchWorkload {
        patterns: vec![literal("ERROR"), literal("ProcessingTime=")],
        ..SearchWorkload::default()
    };
    let report = must(run_search(data.path(), &workload, &plan(1)));
    assert_eq!(fact(&report, "patterns"), "2");
    assert_eq!(
        fact(&report, "matches"),
        (occurrences(&data, "ERROR") + occurrences(&data, "ProcessingTime=")).to_string()
    );
}

#[test]
fn results_are_kept_up_to_the_cap_when_asked() {
    let data = Dataset::small();
    let workload = SearchWorkload {
        patterns: vec![literal("ProcessingTime=")],
        keep: Some(10),
        ..SearchWorkload::default()
    };
    let report = must(run_search(data.path(), &workload, &plan(1)));
    assert_eq!(fact(&report, "kept"), "10");
    assert_eq!(
        fact(&report, "matches"),
        occurrences(&data, "ProcessingTime=").to_string()
    );
}

#[test]
fn invalid_searches_are_refused() {
    let data = Dataset::small();
    let refused = |workload: SearchWorkload| run_search(data.path(), &workload, &plan(1)).is_err();
    assert!(refused(SearchWorkload::default()), "no pattern");
    assert!(refused(SearchWorkload {
        patterns: vec![SearchPattern::Regex("(".to_owned())],
        ..SearchWorkload::default()
    }));
    assert!(refused(SearchWorkload {
        patterns: vec![literal("a")],
        chunk_len: 0,
        ..SearchWorkload::default()
    }));
}

#[test]
fn the_segment_length_is_reported_and_changes_no_match() {
    let data = Dataset::small();
    let matches = |segment_len| {
        let workload = SearchWorkload {
            patterns: vec![literal("ERROR")],
            segment_len,
            ..SearchWorkload::default()
        };
        let report = must(run_search(data.path(), &workload, &plan(1)));
        assert_eq!(fact(&report, "segment_len"), segment_len.to_string());
        fact(&report, "matches").to_owned()
    };
    assert_eq!(matches(4096), matches(logsy_search::DEFAULT_SEGMENT_LEN));
}
