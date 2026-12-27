//! Licence check, licence inventory and third-party notices for Logsy
//! (ADR 0001 "Licensing").
//!
//! The licences come from `cargo metadata` and what is really compiled from
//! `cargo tree`: the graph in `cargo metadata` also holds optional packages
//! that no enabled feature builds. A reviewed policy file
//! ([`LicencePolicy`]) holds the allowed licences and the approved exceptions.
//!
//! - [`find_violations`] reports every compiled package whose licence the
//!   policy does not allow, or whose expression is not understood.
//! - [`render_inventory`] writes the list of every locked package.
//! - [`render_notices`] writes the notices that ship with Logsy, with the full
//!   licence texts.
//!
//! The licences are the ones that the packages declare. Nothing here is legal
//! advice.

mod check_error;
mod compiled_trees;
mod inventory;
mod licence_expression;
mod licence_files;
mod licence_policy;
mod licence_rule;
mod notices;
mod packages;

pub use check_error::CheckError;
pub use compiled_trees::CompiledTrees;
pub use inventory::render_inventory;
pub use licence_policy::LicencePolicy;
pub use licence_rule::{Violation, find_violations, unused_exceptions};
pub use notices::{Notices, render_notices};
pub use packages::Packages;

/// Whether a committed file holds the generated text. A checkout may have
/// CRLF line endings (`core.autocrlf`); every other difference counts.
pub fn is_current(committed: &str, generated: &str) -> bool {
    committed.replace("\r\n", "\n") == generated
}
