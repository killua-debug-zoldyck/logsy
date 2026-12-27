//! What an evidence export takes, what the user chose, and how far it is.

use std::path::{Path, PathBuf};

use super::RedactionDraft;

/// What leaves Logsy. The user picks it for every export: nothing is
/// chosen beforehand, so raw records are never exported by forgetting a
/// setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvidenceChoice {
    /// The records exactly as logged, with every secret in them.
    Raw,
    /// The records with every match of these rules replaced, exactly as
    /// their [preview](crate::Workbench::preview_redaction) showed, which
    /// must be current.
    Redacted(RedactionDraft),
}

impl EvidenceChoice {
    /// Whether the records are written with some of their text replaced.
    pub fn is_redacted(&self) -> bool {
        match self {
            Self::Raw => false,
            Self::Redacted(_) => true,
        }
    }
}

/// The bookmarks that an export would take now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvidencePick {
    /// Current bookmarks, each one record.
    pub records: usize,
    /// Open files they are in.
    pub files: usize,
    /// Bookmarks left out: stale, unverified, or of a file not read yet.
    pub left_out: usize,
}

/// How far an evidence export is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvidenceStage {
    /// A task writes it.
    Exporting,
    /// Every file was written and the export marked complete.
    Exported {
        /// Records written.
        records: u64,
        /// Bytes in the records file.
        bytes: u64,
        /// The records file, in the destination folder.
        records_file: PathBuf,
    },
    /// The user stopped it. What was written is kept, not marked complete.
    Cancelled,
    /// It was not started, or stopped, for this reason.
    Failed(String),
}

/// The last evidence export: where to, what was chosen, and how far it is.
#[derive(Clone, Debug)]
pub struct EvidenceExportStatus {
    pub(crate) destination: PathBuf,
    pub(crate) choice: EvidenceChoice,
    pub(crate) stage: EvidenceStage,
}

impl EvidenceExportStatus {
    /// The new folder it writes.
    pub fn destination(&self) -> &Path {
        &self.destination
    }

    /// What the user chose to export.
    pub fn choice(&self) -> &EvidenceChoice {
        &self.choice
    }

    /// How far it is.
    pub fn stage(&self) -> &EvidenceStage {
        &self.stage
    }
}
