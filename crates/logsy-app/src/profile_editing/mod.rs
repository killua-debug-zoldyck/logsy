//! Making a profile of one's own (UI redesign phase 6): the editor's text
//! and form, which part of the form an error names, and the files profiles
//! are loaded from and saved to. Nothing here draws.

mod form_part;
mod profile_editor;
mod profile_file;

pub(crate) use form_part::{FieldPart, FormPart};
pub(crate) use profile_editor::{EditorView, ProfileEditor};
pub(crate) use profile_file::{ProfileFileJob, ProfileFileWork};
pub use profile_file::{ProfileFileStage, ProfileFileStatus};
