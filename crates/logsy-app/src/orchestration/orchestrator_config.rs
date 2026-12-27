use crate::OrchestratorError;

/// Default number of worker threads.
///
/// Provisional, like every default here: ADR 0002 requires capacities chosen
/// from measurement, and the benchmarks must confirm or replace them.
/// Four workers let indexing, decoding and search of a few sources proceed
/// together without oversubscribing a typical laptop.
pub const DEFAULT_WORKERS: usize = 4;
/// Default number of accepted tasks waiting for a worker. Provisional.
pub const DEFAULT_TASK_QUEUE_CAPACITY: usize = 64;
/// Default number of updates waiting to be read by the UI. Provisional.
pub const DEFAULT_UPDATE_QUEUE_CAPACITY: usize = 256;

/// Largest accepted worker count; a guard against configuration mistakes.
pub const MAX_WORKERS: usize = 256;
/// Largest accepted task queue capacity; a guard against configuration
/// mistakes.
pub const MAX_TASK_QUEUE_CAPACITY: usize = 65_536;
/// Largest accepted update queue capacity; a guard against configuration
/// mistakes.
pub const MAX_UPDATE_QUEUE_CAPACITY: usize = 1_048_576;

/// Validated sizes of an [`Orchestrator`](crate::Orchestrator)'s threads and
/// queues. Every queue is bounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrchestratorConfig {
    workers: usize,
    task_queue_capacity: usize,
    update_queue_capacity: usize,
}

impl OrchestratorConfig {
    /// Checks and stores the sizes.
    ///
    /// # Errors
    ///
    /// Returns [`OrchestratorError::InvalidConfig`] naming the first value
    /// that is zero or above its maximum.
    pub fn new(
        workers: usize,
        task_queue_capacity: usize,
        update_queue_capacity: usize,
    ) -> Result<Self, OrchestratorError> {
        check("workers", workers, MAX_WORKERS)?;
        check(
            "task_queue_capacity",
            task_queue_capacity,
            MAX_TASK_QUEUE_CAPACITY,
        )?;
        check(
            "update_queue_capacity",
            update_queue_capacity,
            MAX_UPDATE_QUEUE_CAPACITY,
        )?;
        Ok(Self {
            workers,
            task_queue_capacity,
            update_queue_capacity,
        })
    }

    /// Number of worker threads.
    pub fn workers(self) -> usize {
        self.workers
    }

    /// Accepted tasks that may wait for a worker.
    pub fn task_queue_capacity(self) -> usize {
        self.task_queue_capacity
    }

    /// Updates that may wait to be read.
    pub fn update_queue_capacity(self) -> usize {
        self.update_queue_capacity
    }
}

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            workers: DEFAULT_WORKERS,
            task_queue_capacity: DEFAULT_TASK_QUEUE_CAPACITY,
            update_queue_capacity: DEFAULT_UPDATE_QUEUE_CAPACITY,
        }
    }
}

fn check(field: &'static str, value: usize, max: usize) -> Result<(), OrchestratorError> {
    if value == 0 || value > max {
        Err(OrchestratorError::InvalidConfig { field, value, max })
    } else {
        Ok(())
    }
}
