use std::path::{Path, PathBuf};
use std::sync::Arc;

use logsy_io::{EncodingChoice, IdentityQuality, PositionedReader, ResetReason, ResolvedEncoding};
use logsy_model::{FileGeneration, SourceId};
use logsy_platform::WalkOptions;
use logsy_workspace::{MAX_SAVED_LABEL_LEN, SavedInvestigation, SavedSource};

use crate::ReadingChoice;

/// A source with at least one tab.
#[derive(Clone, Debug)]
pub struct SessionSource {
    pub(super) id: SourceId,
    pub(super) path: PathBuf,
    pub(super) choice: EncodingChoice,
    pub(super) label: String,
    pub(super) origin: Origin,
    /// Which files of it to open, if the user chose a folder with these
    /// options. Without them a folder opens its own files.
    pub(super) walk: Option<WalkOptions>,
    /// How to read it in time order.
    pub(super) reading: ReadingChoice,
    pub(super) stage: SourceStage,
}

/// How far opening a source got.
#[derive(Clone, Debug)]
pub enum SourceStage {
    /// A task is opening it, or waits to.
    Opening,
    /// It is open.
    Open(OpenFile),
    /// It could not be opened. [`Session::retry`](crate::Session::retry) tries
    /// again.
    Failed {
        /// Why, and what the user can do.
        reason: String,
    },
}

/// The open file of a source.
#[derive(Clone, Debug)]
pub struct OpenFile {
    /// The file. A task that still reads it keeps it open after the source
    /// was closed, until the task ends.
    pub reader: Arc<PositionedReader>,
    /// Its encoding.
    pub encoding: ResolvedEncoding,
    /// Its generation.
    pub generation: FileGeneration,
    /// Why the file is not the one that was open before, if it was open
    /// before and is not the same.
    pub changed: Option<ResetReason>,
    /// How reliably the file was recognised, if it was open before.
    pub quality: Option<IdentityQuality>,
}

/// Where a source comes from, which says how to open it.
#[derive(Clone, Debug)]
pub(super) enum Origin {
    /// Opened for the first time.
    New,
    /// Closed in this session: recognised by its entry in the history.
    History,
    /// Part of a saved investigation, at this place in it.
    Saved {
        investigation: Arc<SavedInvestigation>,
        place: usize,
    },
}

impl SessionSource {
    /// A source that is not open yet.
    pub(super) fn opening(
        id: SourceId,
        path: PathBuf,
        choice: EncodingChoice,
        origin: Origin,
    ) -> Self {
        let saved_label = saved(&origin).map(|source| source.label.clone());
        let reading = saved(&origin).map(|source| ReadingChoice {
            profile: source.profile.clone(),
            time_zone: source.time_zone.clone(),
            reference_year: source.reference_year,
        });
        Self {
            id,
            label: saved_label.unwrap_or_else(|| label_for(&path)),
            path,
            choice,
            origin,
            walk: None,
            reading: reading.unwrap_or_default(),
            stage: SourceStage::Opening,
        }
    }

    /// The source.
    pub fn id(&self) -> SourceId {
        self.id
    }

    /// The full path it is opened from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The name shown for it.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// How its encoding is chosen.
    pub fn choice(&self) -> EncodingChoice {
        self.choice
    }

    /// Whether the user opened it as a folder with options.
    pub fn is_chosen_folder(&self) -> bool {
        self.walk.is_some()
    }

    /// How the user chose to read it in time order.
    pub fn reading(&self) -> &ReadingChoice {
        &self.reading
    }

    /// How far opening it got.
    pub fn stage(&self) -> &SourceStage {
        &self.stage
    }

    /// The file, if it is open.
    pub fn file(&self) -> Option<&OpenFile> {
        match &self.stage {
            SourceStage::Open(file) => Some(file),
            SourceStage::Opening | SourceStage::Failed { .. } => None,
        }
    }

    /// What the saved investigation it comes from says about it.
    pub(super) fn saved(&self) -> Option<&SavedSource> {
        saved(&self.origin)
    }
}

fn saved(origin: &Origin) -> Option<&SavedSource> {
    match origin {
        Origin::Saved {
            investigation,
            place,
        } => investigation.sources.get(*place),
        Origin::New | Origin::History => None,
    }
}

/// The file name, no longer than a saved investigation allows.
fn label_for(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let mut label = name.to_string_lossy().into_owned();
    label.truncate(label.floor_char_boundary(MAX_SAVED_LABEL_LEN));
    label
}
