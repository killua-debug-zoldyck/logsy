//! Builds minimal `cargo metadata --format-version 1` documents for tests.

use serde_json::{Value, json};

/// The dependency kind cargo records in `resolve.nodes[].deps[].dep_kinds`.
#[derive(Clone, Copy)]
pub enum Kind {
    Normal,
    Dev,
    Build,
}

/// A package graph: workspace members, external packages and the edges
/// between them.
#[derive(Default)]
pub struct Metadata {
    members: Vec<&'static str>,
    externals: Vec<&'static str>,
    edges: Vec<(&'static str, &'static str, Kind)>,
}

impl Metadata {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn member(mut self, name: &'static str) -> Self {
        self.members.push(name);
        self
    }

    pub fn external(mut self, name: &'static str) -> Self {
        self.externals.push(name);
        self
    }

    pub fn edge(self, from: &'static str, to: &'static str) -> Self {
        self.edge_of_kind(from, to, Kind::Normal)
    }

    pub fn edge_of_kind(mut self, from: &'static str, to: &'static str, kind: Kind) -> Self {
        self.edges.push((from, to, kind));
        self
    }

    pub fn to_json(&self) -> String {
        let id = |name: &str| format!("id-of-{name}");
        let names = self.members.iter().chain(&self.externals);

        let packages: Vec<Value> = names
            .clone()
            .map(|name| json!({ "name": name, "id": id(name) }))
            .collect();
        let nodes: Vec<Value> = names
            .map(|name| {
                let deps: Vec<Value> = self
                    .edges
                    .iter()
                    .filter(|(from, _, _)| from == name)
                    .map(|(_, to, kind)| {
                        let kind = match kind {
                            Kind::Normal => Value::Null,
                            Kind::Dev => json!("dev"),
                            Kind::Build => json!("build"),
                        };
                        json!({
                            "name": to.replace('-', "_"),
                            "pkg": id(to),
                            "dep_kinds": [{ "kind": kind, "target": null }],
                        })
                    })
                    .collect();
                json!({ "id": id(name), "deps": deps })
            })
            .collect();
        let members: Vec<String> = self.members.iter().map(|name| id(name)).collect();

        json!({
            "packages": packages,
            "workspace_members": members,
            "resolve": { "nodes": nodes, "root": null },
            "version": 1,
        })
        .to_string()
    }
}
