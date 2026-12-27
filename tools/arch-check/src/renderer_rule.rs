use crate::dependency_paths::paths_to;
use crate::package_graph::PackageGraph;
use crate::{FORBIDDEN_RENDERER_CRATES, Violation};

/// No workspace crate needs a renderer other than glow, in any way: one that
/// is only built already costs the size and memory that ADR 0001 avoids.
pub(crate) fn check(graph: &PackageGraph) -> Vec<Violation> {
    graph
        .member_ids()
        .flat_map(|id| paths_to(graph, id, &FORBIDDEN_RENDERER_CRATES, |_| true))
        .map(|path| Violation::ForbiddenRenderer { path })
        .collect()
}
