//! Loading a profile from a file and saving one to a new file. Both touch
//! the disk, so they run as a task; the window only says how far they are.

use std::path::PathBuf;

use logsy_parser::ProfileLimits;
use logsy_workspace::{SavedParserProfile, export_parser_profile, import_parser_profile};

use crate::{DisplayText, YourProfile};

/// What is done with a profile file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProfileFileWork {
    /// Read and check the profile at the path.
    Load,
    /// Check this text and write it to a new file at the path; an existing
    /// file is never replaced.
    Save(String),
}

/// One load or save, as the task runs it.
#[derive(Clone, Debug)]
pub(crate) struct ProfileFileJob {
    pub(crate) path: PathBuf,
    pub(crate) work: ProfileFileWork,
}

impl ProfileFileJob {
    /// The profile that was loaded or saved, or why not, in a sentence.
    pub(crate) fn run(&self) -> Result<YourProfile, String> {
        let limits = ProfileLimits::default();
        let path = Some(self.path.clone());
        match &self.work {
            ProfileFileWork::Load => match import_parser_profile(&self.path, &limits) {
                Ok(profile) => Ok(YourProfile::of_text(profile.text(), path)),
                Err(error) => Err(format!("Not loaded: {}.", safe(&error.to_string()))),
            },
            ProfileFileWork::Save(text) => {
                let saved = SavedParserProfile::parse(text, &limits)
                    .and_then(|profile| export_parser_profile(&self.path, &profile));
                match saved {
                    Ok(()) => Ok(YourProfile::of_text(text, path)),
                    Err(error) => Err(format!("Not saved: {}.", safe(&error.to_string()))),
                }
            }
        }
    }
}

/// How far the last load or save is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileFileStage {
    /// The task runs.
    Working,
    /// The profile was loaded; it is in Your profiles.
    Loaded(YourProfile),
    /// The profile was saved to a new file; it is in Your profiles.
    Saved(YourProfile),
    /// Why it was not loaded or saved, in a sentence.
    Failed(String),
}

/// The last load or save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileFileStatus {
    /// Which request it answers: each load or save has a new one, and only
    /// the last is kept.
    pub request: u64,
    /// The file.
    pub path: PathBuf,
    /// Whether it is a save; else a load.
    pub saves: bool,
    /// How far it is.
    pub stage: ProfileFileStage,
}

/// Errors quote the profile's text and the path.
fn safe(text: &str) -> String {
    DisplayText::new(&text.replace('\n', " "), 0, 400)
        .text()
        .to_owned()
}
