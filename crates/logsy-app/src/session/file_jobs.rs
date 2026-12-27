use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use logsy_model::{CancellationToken, SourceId};

use super::file_job::{FileAnswer, FileJob};
use crate::volume::volume;
use crate::{
    Orchestrator, OrchestratorConfig, OrchestratorError, Progress, TaskOutcome, UpdateKind,
    UpdateSignal, ViewId,
};

/// What runs a job on a worker thread; tests put their own in its place.
/// The last argument takes its progress.
pub(super) type Runner =
    dyn Fn(FileJob, &CancellationToken, &dyn Fn(Progress)) -> FileAnswer + Send + Sync;

/// The file jobs that run now.
///
/// A file on a share that went away can hold its thread for minutes, and
/// nothing can interrupt it. So that others do not wait for it:
///
/// - one source has at most one job at a time, which also keeps its jobs in
///   order;
/// - one volume (a drive or a share) never has a job on every thread.
pub(super) struct FileJobs {
    orchestrator: Orchestrator<FileAnswer>,
    runner: Arc<Runner>,
    running: BTreeMap<ViewId, Running>,
    workers: usize,
    last_view: u64,
}

struct Running {
    source: SourceId,
    volume: OsString,
    /// Nobody waits for its answer any more.
    abandoned: bool,
    progress: Option<Progress>,
}

impl FileJobs {
    pub(super) fn start(
        config: OrchestratorConfig,
        signal: Arc<UpdateSignal>,
        runner: Arc<Runner>,
    ) -> Result<Self, OrchestratorError> {
        Ok(Self {
            orchestrator: Orchestrator::start_waking(config, signal)?,
            runner,
            running: BTreeMap::new(),
            workers: config.workers(),
            last_view: 0,
        })
    }

    /// Whether a job for `source`, whose file is at `path`, may start now.
    pub(super) fn has_room(&self, source: SourceId, path: &Path) -> bool {
        let volume = volume(path);
        let mut on_volume = 0;
        for running in self.running.values() {
            if running.source == source {
                return false;
            }
            on_volume += usize::from(running.volume == volume);
        }
        self.running.len() < self.workers && on_volume < self.workers.saturating_sub(1).max(1)
    }

    /// Starts `job` for `source`.
    pub(super) fn run(
        &mut self,
        source: SourceId,
        path: &Path,
        job: FileJob,
    ) -> Result<(), OrchestratorError> {
        self.last_view += 1;
        let view = ViewId::from_raw(self.last_view);
        let runner = Arc::clone(&self.runner);
        self.orchestrator.submit(view, move |context| {
            let report = |progress| context.report_progress(progress);
            TaskOutcome::Completed(runner(job, context.cancellation_token(), &report))
        })?;
        let running = Running {
            source,
            volume: volume(path),
            abandoned: false,
            progress: None,
        };
        self.running.insert(view, running);
        Ok(())
    }

    /// Cancels what opens `source`. Its answer is dropped when it comes, and
    /// the file with it. Evidence is still taken: the history wants it.
    pub(super) fn abandon(&mut self, source: SourceId) {
        for (view, running) in &mut self.running {
            if running.source == source {
                running.abandoned = true;
                self.orchestrator.cancel(*view);
            }
        }
    }

    /// How far the job of `source` is, if it says so.
    pub(super) fn progress(&self, source: SourceId) -> Option<Progress> {
        let mut running = self.running.values();
        running
            .find(|running| running.source == source && !running.abandoned)?
            .progress
    }

    /// The next answer that somebody waits for, without blocking.
    pub(super) fn next_answer(&mut self) -> Option<(SourceId, FileAnswer)> {
        while let Some(update) = self.orchestrator.try_next_update() {
            let outcome = match update.kind {
                UpdateKind::Finished(outcome) => outcome,
                UpdateKind::Progress(progress) => {
                    if let Some(running) = self.running.get_mut(&update.view) {
                        running.progress = Some(progress);
                    }
                    continue;
                }
                UpdateKind::Partial(_) => continue,
            };
            self.orchestrator.close_view(update.view);
            let Some(running) = self.running.remove(&update.view) else {
                continue;
            };
            let answer = match outcome {
                TaskOutcome::Completed(answer) => answer,
                TaskOutcome::Cancelled => FileAnswer::Cancelled,
                TaskOutcome::Panicked => FileAnswer::Failed(
                    "Logsy failed while it opened the file; the console has the details".to_owned(),
                ),
            };
            if !running.abandoned {
                return Some((running.source, answer));
            }
        }
        None
    }

    /// Cancels every job and joins the threads.
    pub(super) fn shutdown(self) {
        self.orchestrator.shutdown();
    }
}
