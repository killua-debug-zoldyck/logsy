use crate::Violation;
use crate::allowlist::Allowlist;
use crate::package_graph::PackageGraph;

/// Every workspace crate has an allowlist entry, every entry names a
/// workspace crate, and every edge between workspace crates is permitted.
pub(crate) fn check(graph: &PackageGraph, allowlist: &Allowlist) -> Vec<Violation> {
    let edges = graph.member_edges();
    let mut violations = Vec::new();

    for crate_name in edges.keys() {
        if !allowlist.contains_crate(crate_name) {
            violations.push(Violation::MissingFromAllowlist {
                crate_name: (*crate_name).to_owned(),
            });
        }
    }
    for crate_name in allowlist.crates() {
        if !edges.contains_key(crate_name) {
            violations.push(Violation::UnknownAllowlistCrate {
                crate_name: crate_name.to_owned(),
            });
        }
    }
    for (from, targets) in &edges {
        for to in targets {
            if !allowlist.permits(from, to) {
                violations.push(Violation::ForbiddenEdge {
                    from: (*from).to_owned(),
                    to: (*to).to_owned(),
                });
            }
        }
    }
    violations
}
