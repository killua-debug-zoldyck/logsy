use crate::dependency_paths::paths_to;
use crate::package_graph::PackageGraph;
use crate::{UI_APPLICATION_CRATE, UI_FRAMEWORK_CRATES, Violation};

/// No workspace crate except the UI application crate has a UI framework
/// crate in its normal dependency tree. Dev- and build-dependency subtrees are
/// excluded because they are not linked into the crate.
pub(crate) fn check(graph: &PackageGraph) -> Vec<Violation> {
    graph
        .member_ids()
        .filter(|id| graph.name(id) != UI_APPLICATION_CRATE)
        .flat_map(|id| paths_to(graph, id, &UI_FRAMEWORK_CRATES, |d| d.is_normal))
        .map(|path| Violation::UiCrateInCoreCrate { path })
        .collect()
}
