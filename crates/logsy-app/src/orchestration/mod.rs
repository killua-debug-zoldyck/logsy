//! Task orchestration: worker threads, bounded queues, cancellation, progress
//! and stale-result protection.

mod orchestrator;
mod orchestrator_config;
mod orchestrator_error;
mod progress;
mod request_epoch;
mod task_context;
mod task_outcome;
mod task_update;
mod view_id;
mod worker_pool;

pub use orchestrator::Orchestrator;
pub use orchestrator_config::{
    DEFAULT_TASK_QUEUE_CAPACITY, DEFAULT_UPDATE_QUEUE_CAPACITY, DEFAULT_WORKERS,
    MAX_TASK_QUEUE_CAPACITY, MAX_UPDATE_QUEUE_CAPACITY, MAX_WORKERS, OrchestratorConfig,
};
pub use orchestrator_error::OrchestratorError;
pub use progress::Progress;
pub use request_epoch::RequestEpoch;
pub use task_context::TaskContext;
pub use task_outcome::TaskOutcome;
pub use task_update::{TaskUpdate, UpdateKind};
pub use view_id::ViewId;
