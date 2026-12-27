use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use logsy_model::CancellationToken;

use super::worker_pool::{QueuedTask, WorkerPool};
use crate::{
    OrchestratorConfig, OrchestratorError, RequestEpoch, TaskContext, TaskOutcome, TaskUpdate,
    UpdateSignal, ViewId,
};

/// Runs tasks on worker threads and delivers only current results.
///
/// Each view has at most one current request. Submitting a new request for a
/// view cancels the previous one and gives the new one a greater
/// [`RequestEpoch`]; updates from older epochs, and from views that were
/// closed, are discarded by [`try_next_update`](Self::try_next_update) and
/// never reach the caller.
///
/// The methods never block, so the UI thread can own the orchestrator. Every
/// queue is bounded by [`OrchestratorConfig`]. Dropping the orchestrator, or
/// calling [`shutdown`](Self::shutdown), cancels every task and joins every
/// worker thread.
pub struct Orchestrator<T: Send + 'static> {
    pool: WorkerPool<T>,
    updates_sender: SyncSender<TaskUpdate<T>>,
    updates: Option<Receiver<TaskUpdate<T>>>,
    views: HashMap<ViewId, CurrentRequest>,
    last_epoch: RequestEpoch,
    signal: Arc<UpdateSignal>,
}

/// The request whose results a view currently accepts.
struct CurrentRequest {
    epoch: RequestEpoch,
    token: CancellationToken,
}

impl<T: Send + 'static> Orchestrator<T> {
    /// Starts the worker threads. Nothing tells the caller about updates: it
    /// has to ask for them.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError::WorkerSpawn`] if a thread cannot be
    /// started; any threads already started are joined first.
    pub fn start(config: OrchestratorConfig) -> Result<Self, OrchestratorError> {
        Self::start_waking(config, Arc::new(UpdateSignal::new(|| {})))
    }

    /// Starts the worker threads and reports every update to `signal` once
    /// it can be read, so that a sleeping window learns of it. After a wake,
    /// read updates until there are none: several can share one wake.
    ///
    /// # Errors
    ///
    /// As for [`start`](Self::start).
    pub fn start_waking(
        config: OrchestratorConfig,
        signal: Arc<UpdateSignal>,
    ) -> Result<Self, OrchestratorError> {
        let pool = WorkerPool::start(config.workers(), config.task_queue_capacity())
            .map_err(OrchestratorError::WorkerSpawn)?;
        let (updates_sender, updates) = sync_channel(config.update_queue_capacity());
        Ok(Self {
            pool,
            updates_sender,
            updates: Some(updates),
            views: HashMap::new(),
            last_epoch: RequestEpoch::ZERO,
            signal,
        })
    }

    /// Queues `job` as the current request of `view` and returns its epoch.
    ///
    /// On success the view's previous request, if any, is cancelled and its
    /// results will be discarded. On failure nothing changes: the previous
    /// request stays current.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError::QueueFull`] if the task queue is full,
    /// [`OrchestratorError::WorkersStopped`] if no worker is running, and
    /// [`OrchestratorError::EpochsExhausted`] if no epoch is left.
    pub fn submit<F>(&mut self, view: ViewId, job: F) -> Result<RequestEpoch, OrchestratorError>
    where
        F: FnOnce(&TaskContext<T>) -> TaskOutcome<T> + Send + 'static,
    {
        let epoch = self
            .last_epoch
            .checked_next()
            .ok_or(OrchestratorError::EpochsExhausted)?;
        let token = CancellationToken::new();
        let context = TaskContext::new(
            view,
            epoch,
            token.clone(),
            self.updates_sender.clone(),
            Arc::clone(&self.signal),
        );
        let task = QueuedTask {
            context,
            job: Box::new(job),
        };
        match self.pool.try_submit(task) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => return Err(OrchestratorError::QueueFull),
            Err(TrySendError::Disconnected(_)) => return Err(OrchestratorError::WorkersStopped),
        }
        self.last_epoch = epoch;
        if let Some(previous) = self.views.insert(view, CurrentRequest { epoch, token }) {
            previous.token.cancel();
        }
        Ok(epoch)
    }

    /// Asks the current request of `view` to stop. Its
    /// [`TaskOutcome::Cancelled`] is still delivered. Does nothing for a view
    /// without a request.
    pub fn cancel(&mut self, view: ViewId) {
        if let Some(current) = self.views.get(&view) {
            current.token.cancel();
        }
    }

    /// Cancels the current request of `view` and forgets the view, so none of
    /// its updates are delivered any more. Call it when a view closes; it
    /// keeps the per-view state bounded by the number of open views.
    pub fn close_view(&mut self, view: ViewId) {
        if let Some(current) = self.views.remove(&view) {
            current.token.cancel();
        }
    }

    /// The next current update, without blocking. Stale updates (older epochs
    /// or closed views) are discarded on the way.
    pub fn try_next_update(&mut self) -> Option<TaskUpdate<T>> {
        let updates = self.updates.as_ref()?;
        // Ends when the queue is empty (or disconnected, which cannot happen
        // while `self` holds a sender).
        while let Ok(update) = updates.try_recv() {
            if self.is_current(&update) {
                return Some(update);
            }
        }
        None
    }

    /// Cancels every task, discards undelivered updates and joins every
    /// worker thread. Running tasks finish at their next cancellation check;
    /// queued tasks do not run.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn is_current(&self, update: &TaskUpdate<T>) -> bool {
        self.views
            .get(&update.view)
            .is_some_and(|current| current.epoch == update.epoch)
    }

    fn stop(&mut self) {
        for (_, current) in self.views.drain() {
            current.token.cancel();
        }
        // Dropping the receiver releases workers blocked on delivering a
        // result to a full queue, so joining cannot deadlock.
        self.updates = None;
        self.pool.shutdown();
    }
}

impl<T: Send + 'static> Drop for Orchestrator<T> {
    fn drop(&mut self) {
        self.stop();
    }
}
