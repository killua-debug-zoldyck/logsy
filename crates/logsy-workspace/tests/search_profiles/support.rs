//! Shared helpers for search profile tests.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_search::{CaseSensitivity, LiteralPattern, RegexLimits, RegexPattern};
use logsy_workspace::{PatternSpec, SearchProfile, SearchProfileError};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-searches-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn literal(text: &str) -> PatternSpec {
    PatternSpec::Literal(LiteralPattern {
        text: text.to_owned(),
        ..LiteralPattern::default()
    })
}

pub fn regex(pattern: &str) -> PatternSpec {
    PatternSpec::Regex(RegexPattern {
        pattern: pattern.to_owned(),
        ..RegexPattern::default()
    })
}

/// One profile with every option used both ways.
pub fn every_option() -> SearchProfile {
    let include = vec![
        literal("exact"),
        PatternSpec::Literal(LiteralPattern {
            text: "Any Case".to_owned(),
            case: CaseSensitivity::Insensitive,
            whole_word: true,
        }),
        regex(r"took \d{4,}ms"),
        PatternSpec::Regex(RegexPattern {
            pattern: "^fatal".to_owned(),
            case: CaseSensitivity::Insensitive,
        }),
    ];
    profile("Slow payments", include, vec![literal("heartbeat")])
}

pub fn profile(name: &str, include: Vec<PatternSpec>, exclude: Vec<PatternSpec>) -> SearchProfile {
    must(SearchProfile::new(
        name,
        include,
        exclude,
        &RegexLimits::default(),
    ))
}

pub fn parse(text: &str) -> Result<SearchProfile, SearchProfileError> {
    SearchProfile::parse(text, &RegexLimits::default())
}

/// The error of a profile text that must be refused.
pub fn refused(text: &str) -> SearchProfileError {
    match parse(text) {
        Ok(_) => panic!("accepted: {text}"),
        Err(error) => error,
    }
}
