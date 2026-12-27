//! Shared helpers for highlight rule tests.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_search::{CaseSensitivity, LiteralPattern, RegexLimits, RegexPattern};
use logsy_workspace::{
    HighlightRule, HighlightRules, HighlightRulesError, HighlightStyle, PatternSpec,
};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-workspace-highlights-{}-{}",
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

pub fn literal(text: &str, style: HighlightStyle) -> HighlightRule {
    HighlightRule {
        pattern: PatternSpec::Literal(LiteralPattern {
            text: text.to_owned(),
            case: CaseSensitivity::Insensitive,
            whole_word: true,
        }),
        style,
    }
}

pub fn regex(pattern: &str, style: HighlightStyle) -> HighlightRule {
    HighlightRule {
        pattern: PatternSpec::Regex(RegexPattern {
            pattern: pattern.to_owned(),
            ..RegexPattern::default()
        }),
        style,
    }
}

pub fn rules(name: &str, rules: Vec<HighlightRule>) -> HighlightRules {
    must(HighlightRules::new(name, rules, &RegexLimits::default()))
}

pub fn example() -> HighlightRules {
    rules(
        "Payments",
        vec![
            literal("timeout", HighlightStyle::Critical),
            regex(r"took \d{4,}ms", HighlightStyle::Important),
        ],
    )
}

pub fn parse(text: &str) -> Result<HighlightRules, HighlightRulesError> {
    HighlightRules::parse(text, &RegexLimits::default())
}

/// The error of a text that must be refused.
pub fn refused(text: &str) -> HighlightRulesError {
    match parse(text) {
        Ok(_) => panic!("accepted: {text}"),
        Err(error) => error,
    }
}
