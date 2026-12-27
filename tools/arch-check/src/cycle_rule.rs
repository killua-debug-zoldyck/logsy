use std::collections::{BTreeMap, BTreeSet};

use crate::Violation;
use crate::package_graph::PackageGraph;

/// Workspace crates form no dependency cycle, counting every dependency kind:
/// the architecture forbids cycles even where Cargo tolerates them, as it does
/// for dev-dependencies.
pub(crate) fn check(graph: &PackageGraph) -> Vec<Violation> {
    let edges = graph.member_edges();
    let mut cycles = BTreeSet::new();
    let mut finished = BTreeSet::new();
    for start in edges.keys() {
        let mut stack = Vec::new();
        visit(start, &edges, &mut stack, &mut finished, &mut cycles);
    }
    cycles
        .into_iter()
        .map(|path| Violation::Cycle { path })
        .collect()
}

fn visit<'a>(
    node: &'a str,
    edges: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    stack: &mut Vec<&'a str>,
    finished: &mut BTreeSet<&'a str>,
    cycles: &mut BTreeSet<Vec<String>>,
) {
    if let Some(position) = stack.iter().position(|on_stack| *on_stack == node) {
        if let Some(cycle) = stack.get(position..) {
            cycles.insert(canonical_cycle(cycle));
        }
        return;
    }
    if finished.contains(node) {
        return;
    }
    stack.push(node);
    for next in edges.get(node).into_iter().flatten() {
        visit(next, edges, stack, finished, cycles);
    }
    stack.pop();
    finished.insert(node);
}

/// Rotates a cycle to start at its smallest crate name and closes it, so the
/// same cycle found from different starting points is reported once.
fn canonical_cycle(cycle: &[&str]) -> Vec<String> {
    let start = cycle
        .iter()
        .enumerate()
        .min_by_key(|(_, name)| **name)
        .map_or(0, |(index, _)| index);
    let mut path: Vec<String> = cycle[start..]
        .iter()
        .chain(&cycle[..start])
        .map(|name| (*name).to_owned())
        .collect();
    if let Some(first) = path.first().cloned() {
        path.push(first);
    }
    path
}
