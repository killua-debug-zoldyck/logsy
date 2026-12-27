use std::path::PathBuf;
use std::sync::Arc;

use logsy_platform::{SavedSettings, Settings, SettingsError, save_settings};

use crate::{
    Orchestrator, OrchestratorConfig, OrchestratorError, TaskOutcome, UpdateKind, UpdateSignal,
    ViewId,
};

/// The one queue of saves, so that one never overtakes another.
const DISK: ViewId = ViewId::from_raw(0);

/// The user's preferences while Logsy runs: those loaded from
/// `settings.toml` when it started, with the changes made since.
///
/// A change is saved by a task, never on the thread that draws, because the
/// settings folder can be on a slow or roaming disk. While one save runs,
/// later changes wait and only the last is saved. Its methods return at once,
/// except [`shutdown`](Self::shutdown).
pub struct PreferenceStore {
    /// Where they are stored; `None` keeps them for this session only.
    place: Option<PathBuf>,
    settings: Settings,
    stored: Stored,
    messages: Vec<String>,
    disk: Orchestrator<Result<SavedSettings, SettingsError>>,
}

/// How the settings in memory and the stored ones compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    /// They are the same, or the last attempt to store them failed.
    Same,
    /// They were changed since.
    Changed,
    /// A task writes them. `true` if they were changed again meanwhile.
    Saving(bool),
}

impl PreferenceStore {
    /// Keeps `settings`, as loaded from `place`, and saves changes there.
    /// `signal` is told when a save has ended.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError`] if the thread cannot be started.
    pub fn start(
        place: Option<PathBuf>,
        settings: Settings,
        signal: Arc<UpdateSignal>,
    ) -> Result<Self, OrchestratorError> {
        let config = OrchestratorConfig::new(1, 1, 1)?;
        Ok(Self {
            place,
            settings,
            stored: Stored::Same,
            messages: Vec::new(),
            disk: Orchestrator::start_waking(config, signal)?,
        })
    }

    /// The preferences now.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Replaces the preferences, and saves them unless they are the same.
    pub fn change(&mut self, settings: Settings) {
        if settings == self.settings {
            return;
        }
        self.settings = settings;
        if self.place.is_none() {
            return;
        }
        self.stored = match self.stored {
            Stored::Same | Stored::Changed => Stored::Changed,
            Stored::Saving(_) => Stored::Saving(true),
        };
        self.save();
    }

    /// Whether a change is not stored yet.
    pub fn is_busy(&self) -> bool {
        self.stored != Stored::Same
    }

    /// Takes what the user should be told: saves that failed, and damaged
    /// files that were kept aside.
    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    /// Takes the answers of finished saves, and starts the next one.
    pub fn poll(&mut self) {
        while let Some(update) = self.disk.try_next_update() {
            let UpdateKind::Finished(outcome) = update.kind else {
                continue;
            };
            self.stored = match self.stored {
                Stored::Saving(true) => Stored::Changed,
                _ => Stored::Same,
            };
            match outcome {
                TaskOutcome::Completed(Ok(saved)) => {
                    if let Some(copy) = saved.kept_aside {
                        self.messages.push(format!(
                            "The settings file could not be used; it is kept as {}.",
                            copy.display()
                        ));
                    }
                }
                // Tried again with the next change.
                TaskOutcome::Completed(Err(reason)) => self.messages.push(reason.to_string()),
                TaskOutcome::Cancelled | TaskOutcome::Panicked => self.messages.push(
                    "Logsy failed while it saved the settings; the console has the details"
                        .to_owned(),
                ),
            }
        }
        if self.stored == Stored::Changed {
            self.save();
        }
    }

    /// Waits for the save that runs, then saves what is not stored yet, and
    /// stops the thread.
    ///
    /// # Errors
    ///
    /// Returns the [`SettingsError`] of that last save, boxed: it is large,
    /// and rare.
    pub fn shutdown(self) -> Result<(), Box<SettingsError>> {
        let Self {
            place,
            settings,
            stored,
            disk,
            ..
        } = self;
        disk.shutdown();
        match place {
            Some(place) if stored != Stored::Same => save_settings(&place, &settings)
                .map(|_| ())
                .map_err(Box::new),
            _ => Ok(()),
        }
    }

    fn save(&mut self) {
        let Some(place) = self.place.clone() else {
            return;
        };
        if matches!(self.stored, Stored::Saving(_)) {
            return;
        }
        let settings = self.settings.clone();
        let submitted = self.disk.submit(DISK, move |_| {
            TaskOutcome::Completed(save_settings(&place, &settings))
        });
        self.stored = match submitted {
            Ok(_) => Stored::Saving(false),
            // The thread has not taken the last task yet: the next poll.
            Err(OrchestratorError::QueueFull) => Stored::Changed,
            // Tried again with the next change, as a failed save.
            Err(error) => {
                self.messages.push(error.to_string());
                Stored::Same
            }
        };
    }
}
