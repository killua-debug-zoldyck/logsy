//! Shared helpers: building rules from profile text and loading fixtures.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_parser::{ParserProfile, ProfileLimits, SeverityRule, TimestampRule};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// Parses a profile, which must be valid.
pub fn profile(text: &str) -> ParserProfile {
    must(
        ParserProfile::parse(text, &ProfileLimits::default()),
        "parse profile",
    )
}

/// The text of a sample profile in `tests/fixtures/profiles`.
pub fn fixture_profile(name: &str) -> ParserProfile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/profiles")
        .join(name);
    profile(&must(std::fs::read_to_string(path), "read fixture profile"))
}

/// A timestamp rule whose pattern captures the whole text, in `format`.
pub fn timestamp_rule(format: &str) -> TimestampRule {
    let text = format!(
        "schema_version = 1\nname = \"t\"\n[timestamp]\npattern = '^(?<timestamp>.+)$'\nformat = '{format}'\n"
    );
    match profile(&text).timestamp() {
        Some(rule) => rule.clone(),
        None => panic!("profile without timestamp rule"),
    }
}

/// A severity rule whose pattern captures the first word.
pub fn severity_rule() -> SeverityRule {
    let text = "schema_version = 1\nname = \"s\"\n[severity]\npattern = '^(?<severity>\\w+)'\n";
    match profile(text).severity() {
        Some(rule) => rule.clone(),
        None => panic!("profile without severity rule"),
    }
}

/// A fresh path under the system temp directory that does not exist yet;
/// the file is removed when dropped.
pub struct TempPath {
    path: PathBuf,
}

impl TempPath {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "logsy-parser-test-{}-{name}-{unique}.log",
            std::process::id()
        ));
        if path.exists() {
            must(std::fs::remove_file(&path), "clear temp file");
        }
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
