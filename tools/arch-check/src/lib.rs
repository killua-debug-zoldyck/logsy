//! Architecture check for the Logsy workspace.
//!
//! Compares the dependency graph reported by `cargo metadata` with a
//! checked-in allowlist of edges between workspace crates, and reports:
//!
//! - an edge between workspace crates, of any dependency kind, that the
//!   allowlist does not permit;
//! - a workspace crate missing from the allowlist, or an allowlist entry for a
//!   crate that is not a workspace member;
//! - a dependency cycle between workspace crates;
//! - a UI framework crate ([`UI_FRAMEWORK_CRATES`]) in the normal dependency
//!   tree of any workspace crate other than [`UI_APPLICATION_CRATE`];
//! - a renderer other than glow ([`FORBIDDEN_RENDERER_CRATES`]) anywhere.
//!
//! The rules come from `docs/how-it-works/architecture.html` and ADR 0001 (requirements
//! 1, 2, 11 and 12).

mod allowlist;
mod allowlist_rules;
mod check_error;
mod cycle_rule;
mod dependency_paths;
mod package_graph;
mod renderer_rule;
mod ui_crate_rule;
mod violation;

pub use check_error::CheckError;
pub use violation::Violation;

use allowlist::Allowlist;
use package_graph::PackageGraph;

/// Crates that only the UI application crate may depend on (ADR 0001).
pub const UI_FRAMEWORK_CRATES: [&str; 4] = ["egui", "eframe", "glow", "winit"];

/// Renderers that the Windows build must not contain: it draws with glow only
/// (ADR 0001, requirement 1).
pub const FORBIDDEN_RENDERER_CRATES: [&str; 2] = ["wgpu", "naga"];

/// The only workspace crate allowed to depend on [`UI_FRAMEWORK_CRATES`].
pub const UI_APPLICATION_CRATE: &str = "logsy-app";

/// Checks `cargo metadata --format-version 1` output against an allowlist.
///
/// Returns every violation found, sorted by rule and then by crate name, so
/// the output is deterministic. An empty list means the graph is allowed.
///
/// # Errors
///
/// Returns [`CheckError`] if the metadata is not valid `cargo metadata` JSON
/// with a resolved dependency graph, or if the allowlist is malformed.
pub fn check(metadata_json: &str, allowlist_text: &str) -> Result<Vec<Violation>, CheckError> {
    let graph = PackageGraph::from_metadata(metadata_json)?;
    let allowlist = Allowlist::parse(allowlist_text)?;

    let mut violations = allowlist_rules::check(&graph, &allowlist);
    violations.extend(cycle_rule::check(&graph));
    violations.extend(ui_crate_rule::check(&graph));
    violations.extend(renderer_rule::check(&graph));
    Ok(violations)
}
