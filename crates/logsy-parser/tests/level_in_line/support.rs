//! Helpers of the tests of `find_level`.

use logsy_parser::{LevelSearchLimit, Severity, find_level};

/// The level word of `line` as it is written, with its meaning.
pub fn level(line: &str) -> Option<(&str, Severity)> {
    let found = find_level(line, LevelSearchLimit::default())?;
    Some((&line[found.range], found.severity))
}
