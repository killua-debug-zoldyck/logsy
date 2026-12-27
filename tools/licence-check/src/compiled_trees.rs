use std::collections::BTreeSet;

use crate::CheckError;

/// `cargo tree --prefix none --format {p}` output for Windows x64, which says
/// what is really compiled.
pub struct CompiledTrees {
    /// What is compiled into Logsy: normal dependencies, without procedural
    /// macros.
    pub product: String,
    /// The same with everything that runs while Logsy is built: build
    /// scripts, procedural macros and what they need.
    pub product_and_build: String,
    /// Everything that the workspace compiles, tests and tools included.
    pub workspace: String,
}

/// The name and version of a package.
pub(crate) type PackageKey = (String, String);

/// The packages of one tree. Each line starts with `name vVERSION`; what
/// follows (a path, `(proc-macro)`, `(*)`) is not needed.
pub(crate) fn packages_of(tree: &str) -> Result<BTreeSet<PackageKey>, CheckError> {
    tree.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next().and_then(|v| v.strip_prefix('v'))) {
                (Some(name), Some(version)) => Ok((name.to_owned(), version.to_owned())),
                _ => Err(CheckError::Tree(format!(
                    "expected `name vVERSION`, found {line:?}"
                ))),
            }
        })
        .collect()
}
