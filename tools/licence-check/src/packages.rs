use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::compiled_trees::{PackageKey, packages_of};
use crate::{CheckError, CompiledTrees};

/// What Logsy needs a package for, on Windows x64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Usage {
    /// Compiled into Logsy.
    Product,
    /// Runs while Logsy is built: build scripts and procedural macros.
    BuildTime,
    /// Compiled for tests, benchmarks or tools only.
    Tooling,
    /// Locked for another system or behind a feature that is off.
    NotCompiled,
}

/// One third-party package of `Cargo.lock`.
pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) version: String,
    /// The declared licence expression.
    pub(crate) licence: Option<String>,
    /// The folder with the package's own files.
    pub(crate) folder: PathBuf,
    /// Names of the packages that depend on this one, sorted.
    pub(crate) used_by: BTreeSet<String>,
    pub(crate) usage: Usage,
}

impl fmt::Display for Package {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.name, self.version)
    }
}

/// Every third-party package of `Cargo.lock`, sorted by name and version.
pub struct Packages {
    all: Vec<Package>,
    workspace_root: PathBuf,
}

impl Packages {
    /// Joins `cargo metadata --format-version 1` (without a platform filter,
    /// so that it lists every locked package) with the trees of what is
    /// compiled.
    ///
    /// # Errors
    ///
    /// Returns [`CheckError`] if either input is not what Cargo writes, or if
    /// a tree holds a package that the metadata does not.
    pub fn new(metadata_json: &str, trees: &CompiledTrees) -> Result<Self, CheckError> {
        let metadata: Value = serde_json::from_str(metadata_json)
            .map_err(|error| CheckError::Metadata(format!("not valid JSON: {error}")))?;
        let mut used_by = dependants(&metadata)?;
        let product = packages_of(&trees.product)?;
        let product_and_build = packages_of(&trees.product_and_build)?;
        let workspace = packages_of(&trees.workspace)?;

        let mut known = BTreeSet::new();
        let mut all = Vec::new();
        for package in array(&metadata, "packages")? {
            let key: PackageKey = (string(package, "name")?, string(package, "version")?);
            known.insert(key.clone());
            // Workspace members have no source.
            if package.get("source").is_none_or(Value::is_null) {
                continue;
            }
            let usage = if product.contains(&key) {
                Usage::Product
            } else if product_and_build.contains(&key) {
                Usage::BuildTime
            } else if workspace.contains(&key) {
                Usage::Tooling
            } else {
                Usage::NotCompiled
            };
            let manifest = PathBuf::from(string(package, "manifest_path")?);
            all.push(Package {
                licence: package
                    .get("license")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                folder: manifest.parent().map(Path::to_owned).unwrap_or_default(),
                used_by: used_by.remove(&string(package, "id")?).unwrap_or_default(),
                usage,
                name: key.0,
                version: key.1,
            });
        }
        for (name, version) in product.iter().chain(&product_and_build).chain(&workspace) {
            if !known.contains(&(name.clone(), version.clone())) {
                return Err(CheckError::Tree(format!(
                    "{name} {version} is not in the cargo metadata"
                )));
            }
        }
        all.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
        Ok(Self {
            all,
            workspace_root: PathBuf::from(string(&metadata, "workspace_root")?),
        })
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Package> {
        self.all.iter()
    }

    pub(crate) fn used_as(&self, usage: Usage) -> impl Iterator<Item = &Package> {
        self.iter().filter(move |package| package.usage == usage)
    }

    /// The folder that holds the workspace's `Cargo.toml`.
    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }
}

/// Names of the direct dependants of each package id.
fn dependants(metadata: &Value) -> Result<BTreeMap<String, BTreeSet<String>>, CheckError> {
    let mut names = BTreeMap::new();
    for package in array(metadata, "packages")? {
        names.insert(string(package, "id")?, string(package, "name")?);
    }
    let resolve = metadata
        .get("resolve")
        .ok_or_else(|| CheckError::Metadata("no `resolve` graph".to_owned()))?;
    let mut dependants: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for node in array(resolve, "nodes")? {
        let id = string(node, "id")?;
        let name = names
            .get(&id)
            .ok_or_else(|| CheckError::Metadata(format!("unknown package {id}")))?;
        for dependency in array(node, "deps")? {
            dependants
                .entry(string(dependency, "pkg")?)
                .or_default()
                .insert(name.clone());
        }
    }
    Ok(dependants)
}

fn array<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>, CheckError> {
    value
        .get(field)
        .and_then(Value::as_array)
        .ok_or_else(|| CheckError::Metadata(format!("missing array `{field}`")))
}

fn string(value: &Value, field: &str) -> Result<String, CheckError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CheckError::Metadata(format!("missing text `{field}`")))
}
