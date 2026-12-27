//! Shared helpers: loading fixture profiles and parsing profile text.

use std::fmt::Display;
use std::path::Path;

use logsy_parser::{ParserProfile, ProfileError, ProfileLimits};

/// Unwraps a setup step, naming it in the panic. Helpers are not `#[test]`
/// functions, so Clippy's test exemption for `unwrap` does not cover them.
pub fn must<T, E: Display>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error}"))
}

/// The text of a sample profile in `tests/fixtures/profiles`.
pub fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/profiles")
        .join(name);
    must(std::fs::read_to_string(path), "read fixture profile")
}

/// Parses `text` with the default limits.
pub fn parse(text: &str) -> Result<ParserProfile, ProfileError> {
    ParserProfile::parse(text, &ProfileLimits::default())
}

/// Parses `text`, which must be a valid profile.
pub fn valid(text: &str) -> ParserProfile {
    must(parse(text), "parse profile")
}

/// Parses `text`, which must be rejected.
pub fn invalid(text: &str) -> ProfileError {
    match parse(text) {
        Ok(profile) => panic!("expected an error, got profile {:?}", profile.name()),
        Err(error) => error,
    }
}

/// A complete profile from a body of TOML after the required header.
pub fn with_header(body: &str) -> String {
    format!("schema_version = 1\nname = \"Test\"\n{body}")
}
