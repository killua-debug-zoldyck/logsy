use std::sync::Arc;
use std::sync::mpsc::SyncSender;

use logsy_model::CancellationToken;

use crate::{Progress, RequestEpoch, TaskOutcome, TaskUpdate, UpdateKind, UpdateSignal, ViewId};

/// What a running task can see of the orchestrator: whether it should stop,
/// which request it serves, and a way to report progress.
#[derive(Debug)]
pub struct TaskContext<T> {
    view: ViewId,
    epoch: RequestEpoch,
    token: CancellationToken,
    updates: SyncSender<TaskUpdate<T>>,
    signal: Arc<UpdateSignal>,
}

impl<T> TaskContext<T> {
    pub(crate) fn new(
        view: ViewId,
        epoch: RequestEpoch,
        token: CancellationToken,
        updates: SyncSender<TaskUpdate<T>>,
        signal: Arc<UpdateSignal>,
    ) -> Self {
        Self {
            view,
            epoch,
            token,
            updates,
            signal,
        }
    }

    /// The view that issued this request.
    pub fn view(&self) -> ViewId {
        self.view
    }

    /// This request's epoch.
    pub fn epoch(&self) -> RequestEpoch {
        self.epoch
    }

    /// Whether the task should stop. Check it at bounded intervals and return
    /// [`TaskOutcome::Cancelled`] once it is true.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// This request's cancellation token, to pass to engines that accept one
    /// (such as `logsy-search`), so they stop at their own checks.
    pub fn cancellation_token(&self) -> &CancellationToken {
        &self.token
    }

    /// Reports progress without ever blocking. When the update queue is full
    /// the report is dropped, because a later report supersedes it (ADR 0002:
    /// a producer drops work it can recompute rather than growing a buffer).
    pub fn report_progress(&self, progress: Progress) {
        let update = self.update(UpdateKind::Progress(progress));
        // Full: dropped by design (above). Disconnected: the orchestrator has
        // shut down and nobody is left to inform.
        if self.updates.try_send(update).is_ok() {
            self.signal.updated();
        }
    }

    /// Delivers part of the result, waiting for queue space so it is never
    /// lost while the orchestrator runs: the backpressure that keeps a fast
    /// task from outrunning the view (ADR 0002). Keep each part bounded, for
    /// example a batch of matches of a fixed maximum size.
    ///
    /// A task whose request was replaced may still send; its parts are
    /// discarded by the orchestrator, and the task should stop at its next
    /// cancellation check.
    pub fn send_partial(&self, part: T) {
        self.deliver(UpdateKind::Partial(part));
    }

    /// Delivers the outcome, waiting for queue space so it is never lost
    /// while the orchestrator runs. This is the backpressure that bounds the
    /// update queue: a worker cannot start its next task until its result has
    /// been accepted.
    pub(crate) fn finish(&self, outcome: TaskOutcome<T>) {
        self.deliver(UpdateKind::Finished(outcome));
    }

    /// Waits for queue space, and wakes the window once the update is in the
    /// queue: before that, it would look and find nothing.
    fn deliver(&self, kind: UpdateKind<T>) {
        // Disconnected: the orchestrator has shut down and discarded its
        // receiver, so the update has no reader. Nothing else can fail.
        if self.updates.send(self.update(kind)).is_ok() {
            self.signal.updated();
        }
    }

    fn update(&self, kind: UpdateKind<T>) -> TaskUpdate<T> {
        TaskUpdate {
            view: self.view,
            epoch: self.epoch,
            kind,
        }
    }
}
