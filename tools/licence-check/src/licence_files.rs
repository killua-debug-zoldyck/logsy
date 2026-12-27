use std::fs;
use std::path::Path;

use crate::CheckError;

/// How the names of licence files start, in any letter case.
const NAME_STARTS: [&str; 6] = [
    "license",
    "licence",
    "copying",
    "unlicense",
    "notice",
    "copyright",
];

/// Names of the licence files at the root of a package's folder, sorted.
pub(crate) fn names(folder: &Path, package: &str) -> Result<Vec<String>, CheckError> {
    let unreadable = |error: std::io::Error| CheckError::LicenceText {
        what: format!("of {package}"),
        reason: error.to_string(),
    };
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if entry.path().is_file() && NAME_STARTS.iter().any(|start| lower.starts_with(start)) {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Reads a licence text with LF line endings, without blanks at the end of
/// lines and without empty lines around it, so that equal texts are equal.
pub(crate) fn read(path: &Path, what: &str) -> Result<String, CheckError> {
    let failed = |reason: String| CheckError::LicenceText {
        what: what.to_owned(),
        reason,
    };
    let bytes = fs::read(path).map_err(|error| failed(error.to_string()))?;
    let text = String::from_utf8(bytes).map_err(|_| failed("it is not UTF-8".to_owned()))?;
    let lines: Vec<&str> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
        .skip_while(|line| line.is_empty())
        .collect();
    Ok(format!("{}\n", lines.join("\n").trim_end()))
}
