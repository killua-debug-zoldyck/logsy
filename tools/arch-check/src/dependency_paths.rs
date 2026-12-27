use std::collections::{BTreeMap, VecDeque};

use crate::package_graph::{Dependency, PackageGraph};

/// The shortest dependency path from `root` to each package whose name is in
/// `wanted`, by name. It follows the dependencies that `follow` accepts, and
/// does not look behind a package it found.
pub(crate) fn paths_to(
    graph: &PackageGraph,
    root: &str,
    wanted: &[&str],
    follow: fn(&Dependency) -> bool,
) -> Vec<Vec<String>> {
    let mut parents: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([root]);
    let mut paths = Vec::new();

    while let Some(id) = queue.pop_front() {
        if wanted.contains(&graph.name(id)) {
            paths.push(path_to(graph, &parents, root, id));
            continue;
        }
        for dependency in graph.dependencies(id).iter().filter(|d| follow(d)) {
            let next = dependency.id.as_str();
            if next != root && !parents.contains_key(next) {
                parents.insert(next, id);
                queue.push_back(next);
            }
        }
    }
    paths
}

fn path_to(
    graph: &PackageGraph,
    parents: &BTreeMap<&str, &str>,
    root: &str,
    target: &str,
) -> Vec<String> {
    let mut path = vec![graph.name(target).to_owned()];
    let mut current = target;
    while current != root {
        match parents.get(current) {
            Some(parent) => {
                path.push(graph.name(parent).to_owned());
                current = parent;
            }
            None => break,
        }
    }
    path.reverse();
    path
}
