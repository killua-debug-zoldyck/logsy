//! Only the start of a line is looked at.

use logsy_parser::{
    DEFAULT_LEVEL_SEARCH_CHARS, LevelSearchLimit, MAX_LEVEL_SEARCH_CHARS, Severity, find_level,
};

#[test]
fn the_whole_word_must_be_within_the_limit() {
    for filler in ["-", "é", "漢"] {
        let line = format!("{} [ERROR] x", filler.repeat(10));
        // 10 characters, a space and the bracket are before the 5 of the word.
        let found = |chars| {
            let limit = LevelSearchLimit::new(chars).unwrap_or_default();
            find_level(&line, limit)
        };
        assert_eq!(found(16), None, "{filler}");
        let level = found(17).map(|level| (&line[level.range], level.severity));
        assert_eq!(level, Some(("ERROR", Severity::Error)), "{filler}");
    }
}

#[test]
fn a_word_that_goes_on_behind_the_limit_is_not_taken_for_a_level() {
    let limit = LevelSearchLimit::new(5).unwrap_or_default();
    assert_eq!(find_level("ERRORS", limit), None);
    assert!(find_level("ERROR x", limit).is_some());
    // All of the line is one word here, and known.
    assert_eq!(find_level("WARNING", limit), None);
}

#[test]
fn limits_are_validated() {
    assert_eq!(
        LevelSearchLimit::default().get(),
        DEFAULT_LEVEL_SEARCH_CHARS
    );
    for valid in [1, MAX_LEVEL_SEARCH_CHARS] {
        assert_eq!(
            LevelSearchLimit::new(valid).map(|limit| limit.get()),
            Ok(valid)
        );
    }
    for invalid in [0, MAX_LEVEL_SEARCH_CHARS + 1] {
        let error = LevelSearchLimit::new(invalid).expect_err("out of range");
        assert!(error.to_string().contains(&invalid.to_string()));
    }
}

#[test]
fn a_very_long_line_costs_no_more_than_its_start() {
    let line = "x ".repeat(8 * 1024 * 1024);
    let started = std::time::Instant::now();
    for _ in 0..1_000 {
        assert_eq!(find_level(&line, LevelSearchLimit::default()), None);
    }
    // Reading all of it would take many seconds.
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
