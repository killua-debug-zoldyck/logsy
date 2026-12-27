use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::CheckError;

/// One resolved dependency of a package.
pub(crate) struct Dependency {
    /// Package id of the dependency.
    pub(crate) id: String,
    /// Whether any of the dependency's kinds is a normal dependency.
    pub(crate) is_normal: bool,
}

/// The resolved package graph from `cargo metadata --format-version 1`.
///
/// Packages are keyed by package id, because two packages may share a name
/// in different versions.
pub(crate) struct PackageGraph {
    names: BTreeMap<String, String>,
    member_ids: BTreeSet<String>,
    dependencies: BTreeMap<String, Vec<Dependency>>,
}

impl PackageGraph {
    pub(crate) fn from_metadata(json: &str) -> Result<Self, CheckError> {
        let metadata: Value = serde_json::from_str(json)
            .map_err(|error| CheckError::Metadata(format!("not valid JSON: {error}")))?;

        let mut names = BTreeMap::new();
        for package in array(&metadata, "packages")? {
            names.insert(string(package, "id")?, string(package, "name")?);
        }

        let member_ids = array(&metadata, "workspace_members")?
            .iter()
            .map(|id| as_string(id, "workspace_members[]"))
            .collect::<Result<_, _>>()?;

        let resolve = metadata
            .get("resolve")
            .filter(|resolve| !resolve.is_null())
            .ok_or_else(|| {
                CheckError::Metadata(
                    "no `resolve` graph; run `cargo metadata` without `--no-deps`".to_owned(),
                )
            })?;
        let mut dependencies = BTreeMap::new();
        for node in array(resolve, "nodes")? {
            let mut node_dependencies = Vec::new();
            for dependency in array(node, "deps")? {
                node_dependencies.push(Dependency {
                    id: string(dependency, "pkg")?,
                    is_normal: has_normal_kind(dependency)?,
                });
            }
            dependencies.insert(string(node, "id")?, node_dependencies);
        }

        Ok(Self {
            names,
            member_ids,
            dependencies,
        })
    }

    /// Package name for an id; falls back to the id for packages cargo did not list.
    pub(crate) fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.names.get(id).map_or(id, String::as_str)
    }

    pub(crate) fn member_ids(&self) -> impl Iterator<Item = &str> {
        self.member_ids.iter().map(String::as_str)
    }

    pub(crate) fn is_member(&self, id: &str) -> bool {
        self.member_ids.contains(id)
    }

    pub(crate) fn dependencies(&self, id: &str) -> &[Dependency] {
        self.dependencies.get(id).map_or(&[], Vec::as_slice)
    }

    /// Edges between workspace members, of any dependency kind, by name.
    pub(crate) fn member_edges(&self) -> BTreeMap<&str, BTreeSet<&str>> {
        self.member_ids()
            .map(|id| {
                let targets = self
                    .dependencies(id)
                    .iter()
                    .filter(|dependency| self.is_member(&dependency.id))
                    .map(|dependency| self.name(&dependency.id))
                    .collect();
                (self.name(id), targets)
            })
            .collect()
    }
}

fn has_normal_kind(dependency: &Value) -> Result<bool, CheckError> {
    let kinds = array(dependency, "dep_kinds")?;
    // A null kind is a normal dependency in cargo metadata format 1.
    Ok(kinds
        .iter()
        .any(|kind| kind.get("kind").is_none_or(Value::is_null)))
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
        .ok_or_else(|| CheckError::Metadata(format!("missing field `{field}`")))
        .and_then(|field_value| as_string(field_value, field))
}

fn as_string(value: &Value, field: &str) -> Result<String, CheckError> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| CheckError::Metadata(format!("`{field}` is not a string")))
}
