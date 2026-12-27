//! The preview that the window shows, and how far it is.

use logsy_model::{FileGeneration, SourceId};
use logsy_parser::{ProfileError, ProfilePreview, TextLocation};

use super::{InvalidTexts, PreviewFrom};
use crate::LineStart;

/// What a preview found.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewReport {
    /// The records and their totals.
    pub preview: ProfilePreview,
    /// The start of each record's first line, or why it cannot be read, in
    /// the order of the records.
    pub lines: Vec<Result<LineStart, String>>,
    /// The text of what is wrong in each record, in the order of the records.
    pub invalid: Vec<InvalidTexts>,
    /// The number of the line it starts at, if it was the marked one.
    pub from_line: Option<u64>,
}

/// How far a preview is.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewStage {
    /// A task reads the file.
    Reading,
    /// What the task found.
    Ready(Box<PreviewReport>),
    /// Why there is nothing to show.
    Failed(String),
}

/// What is wrong in the profile's text, as the engine says it: the key's
/// dotted path, such as `fields[2].pattern` (zero-based), and its place in
/// the text, so that an editor can show it at its field and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileFault {
    /// The key's dotted path; empty for the text as a whole.
    pub key: String,
    /// Where in the text, if known.
    pub at: Option<TextLocation>,
}

impl ProfileFault {
    /// The fault of `error`.
    pub fn of(error: &ProfileError) -> Self {
        Self {
            key: error.key().to_owned(),
            at: error.location(),
        }
    }
}

/// The one preview there is.
#[derive(Clone, Debug, PartialEq)]
pub struct ActivePreview {
    /// The source.
    pub source: SourceId,
    /// Where it starts.
    pub from: PreviewFrom,
    /// The file generation it reads; `None` if the source has no open file.
    pub generation: Option<FileGeneration>,
    /// How far it is.
    pub stage: PreviewStage,
    /// What is wrong in the profile's text, if that is why it failed.
    pub fault: Option<ProfileFault>,
}
