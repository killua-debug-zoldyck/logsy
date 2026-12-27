use std::collections::{BTreeMap, BTreeSet};

use crate::CheckError;

/// Permitted dependencies between workspace crates, parsed from lines of the
/// form `crate -> dependency, dependency`. `#` starts a comment.
pub(crate) struct Allowlist {
    entries: BTreeMap<String, BTreeSet<String>>,
}

impl Allowlist {
    pub(crate) fn parse(text: &str) -> Result<Self, CheckError> {
        let mut entries = BTreeMap::new();
        for (index, raw_line) in text.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let (crate_name, dependencies) = parse_entry(line, line_number)?;
            if entries.insert(crate_name.clone(), dependencies).is_some() {
                return Err(CheckError::Allowlist {
                    line: line_number,
                    reason: format!("crate {crate_name} is listed more than once"),
                });
            }
        }
        Ok(Self { entries })
    }

    pub(crate) fn crates(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub(crate) fn contains_crate(&self, crate_name: &str) -> bool {
        self.entries.contains_key(crate_name)
    }

    pub(crate) fn permits(&self, from: &str, to: &str) -> bool {
        self.entries
            .get(from)
            .is_some_and(|dependencies| dependencies.contains(to))
    }
}

fn parse_entry(line: &str, line_number: usize) -> Result<(String, BTreeSet<String>), CheckError> {
    let malformed = |reason: &str| CheckError::Allowlist {
        line: line_number,
        reason: reason.to_owned(),
    };
    let (crate_name, dependencies) = line
        .split_once("->")
        .ok_or_else(|| malformed("expected `crate -> dependency, dependency`"))?;
    let crate_name = crate_name.trim();
    if crate_name.is_empty() || crate_name.contains(char::is_whitespace) {
        return Err(malformed("expected one crate name before `->`"));
    }
    let mut parsed = BTreeSet::new();
    for dependency in dependencies.split(',').map(str::trim) {
        if dependency.is_empty() {
            continue;
        }
        if dependency.contains(char::is_whitespace) {
            return Err(malformed("separate dependencies with commas"));
        }
        parsed.insert(dependency.to_owned());
    }
    Ok((crate_name.to_owned(), parsed))
}
