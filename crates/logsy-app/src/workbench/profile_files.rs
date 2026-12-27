//! Your profiles, and loading and saving profile files, on a thread of
//! their own so that a slow disk or a dead share holds up nothing else.

use std::path::PathBuf;
use std::sync::Arc;

use crate::profile_editing::{ProfileFileJob, ProfileFileWork};
use crate::{
    Orchestrator, OrchestratorConfig, OrchestratorError, ProfileFileStage, ProfileFileStatus,
    TaskOutcome, UpdateKind, UpdateSignal, ViewId, Workbench, YourProfile, YourProfiles,
};

/// One: a file is loaded or saved at a time.
const WORKERS: usize = 1;
/// Loads and saves that can wait: one asked for after another is queued
/// while the one before, whose answer is dropped, ends.
const WAITING_TASKS: usize = 4;
/// Their answers.
const WAITING_ANSWERS: usize = 4;

const FILES: ViewId = ViewId::from_raw(0);

type Answer = Result<YourProfile, String>;

/// Your profiles and the thread that loads and saves them.
pub(super) struct ProfileFiles {
    tasks: Orchestrator<Answer>,
    current: Option<ProfileFileStatus>,
    /// The number of the last request.
    requests: u64,
    yours: YourProfiles,
}

impl ProfileFiles {
    pub(super) fn start(signal: Arc<UpdateSignal>) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)?;
        Ok(Self {
            tasks: Orchestrator::start_waking(config, signal)?,
            current: None,
            requests: 0,
            yours: YourProfiles::default(),
        })
    }

    pub(super) fn shutdown(self) {
        self.tasks.shutdown();
    }
}

impl Workbench {
    /// The profiles of this session that are not built in: those loaded or
    /// saved, and those that open sources are read with.
    pub fn your_profiles(&self) -> YourProfiles {
        let mut all = self.profile_files.yours.clone();
        for source in self.session.sources() {
            let reading = source.reading();
            if reading.builtin().is_none()
                && let Some(text) = &reading.profile
                && !all.all().iter().any(|known| known.has_text(text))
            {
                all.add(YourProfile::of_text(text, None));
            }
        }
        all
    }

    /// Loads the profile file at `path`, in a task, in place of any load or
    /// save before, whose answer is then dropped. A profile that is valid
    /// joins Your profiles; nothing else changes.
    pub fn load_profile_file(&mut self, path: PathBuf) {
        self.start_profile_file(ProfileFileJob {
            path,
            work: ProfileFileWork::Load,
        });
    }

    /// Saves the profile `text` to a new file at `path`, in a task. An
    /// existing file is never replaced. A saved profile joins Your profiles.
    pub fn save_profile_file(&mut self, path: PathBuf, text: String) {
        self.start_profile_file(ProfileFileJob {
            path,
            work: ProfileFileWork::Save(text),
        });
    }

    fn start_profile_file(&mut self, job: ProfileFileJob) {
        let files = &mut self.profile_files;
        files.tasks.close_view(FILES);
        files.requests = files.requests.wrapping_add(1);
        let request = files.requests;
        let path = job.path.clone();
        let saves = matches!(job.work, ProfileFileWork::Save(_));
        let submitted = files
            .tasks
            .submit(FILES, move |_| TaskOutcome::Completed(job.run()));
        let stage = match submitted {
            Ok(_) => ProfileFileStage::Working,
            Err(error) => ProfileFileStage::Failed(format!("Logsy is busy: {error}.")),
        };
        files.current = Some(ProfileFileStatus {
            request,
            path,
            saves,
            stage,
        });
        self.signal.updated();
    }

    /// The last load or save, if one was asked for.
    pub fn profile_file(&self) -> Option<&ProfileFileStatus> {
        self.profile_files.current.as_ref()
    }

    /// Forgets the last load or save, so that its answer says nothing more.
    pub fn forget_profile_file(&mut self) {
        let files = &mut self.profile_files;
        files.tasks.close_view(FILES);
        files.current = None;
    }

    /// Takes over the answer of the last load or save.
    pub(super) fn poll_profile_files(&mut self) {
        let files = &mut self.profile_files;
        while let Some(update) = files.tasks.try_next_update() {
            // The orchestrator drops the answer to a request before the
            // last one, whose view was closed.
            let UpdateKind::Finished(TaskOutcome::Completed(answer)) = update.kind else {
                continue;
            };
            let Some(current) = &mut files.current else {
                continue;
            };
            current.stage = match answer {
                Ok(profile) => {
                    files.yours.add(profile.clone());
                    if current.saves {
                        ProfileFileStage::Saved(profile)
                    } else {
                        ProfileFileStage::Loaded(profile)
                    }
                }
                Err(why) => ProfileFileStage::Failed(why),
            };
        }
    }
}
