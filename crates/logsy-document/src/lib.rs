//! Strict, versioned TOML documents.
//!
//! Every TOML file Logsy reads (parser profiles, settings, saved searches and
//! definitions) follows the same rules, which live here once (ADR 0003, ADR
//! 0011):
//!
//! - the text is bounded in size before it is parsed;
//! - the document carries an integer `schema_version`, checked **before**
//!   anything else, so a newer file is refused for its version and not for a
//!   key this version does not know;
//! - unknown keys are refused, so a typo never silently drops a setting;
//! - the first problem is reported as a [`DocumentError`] naming the key's
//!   dotted path, its line and column, and how to fix it.
//!
//! [`read_document`] (or [`read_versioned_document`], for a schema with
//! several versions) applies the first rules and hands the document's root
//! [`Section`] to the caller, which maps it onto its own types with typed,
//! located access to each key. [`DocumentWriter`] writes documents that read
//! back the same.
//!
//! The `toml` crate is used for parsing only, without `serde` (its derive
//! macro would bring in `unicode-ident`, whose data licence is not allowed
//! here). This crate depends on no other Logsy crate and on no UI framework.

mod document_error;
mod document_reader;
mod document_writer;
mod section;
mod text_location;

pub use document_error::{DocumentError, DocumentErrorKind, KeyLocation};
pub use document_reader::{read_document, read_versioned_document};
pub use document_writer::{DocumentWriter, toml_string};
pub use section::{Located, Section};
pub use text_location::TextLocation;

/// The key every document starts with.
pub const SCHEMA_VERSION_KEY: &str = "schema_version";
