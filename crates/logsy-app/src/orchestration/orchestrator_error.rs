use std::error::Error;
use std::fmt;
use std::io;

/// Errors from configuring or using an [`Orchestrator`](crate::Orchestrator).
#[derive(Debug)]
#[non_exhaustive]
pub enum OrchestratorError {
    /// A configuration value is out of range.
    InvalidConfig {
        /// The configuration field.
        field: &'static str,
        /// The rejected value.
        value: usize,
        /// The largest accepted value; the smallest is 1.
        max: usize,
    },
    /// The task queue is full. The request was not accepted and the view's
    /// current request is unchanged; retry later or tell the user.
    QueueFull,
    /// Every worker thread has stopped, so no task can run.
    WorkersStopped,
    /// Every request epoch has been used. Not reachable in practice with
    /// `u64` epochs, but reported rather than wrapped, since a wrapped epoch
    /// would make stale results look current.
    EpochsExhausted,
    /// A worker thread could not be started.
    WorkerSpawn(io::Error),
}

impl fmt::Display for OrchestratorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { field, value, max } => write!(
                formatter,
                "invalid orchestrator setting {field} = {value}: it must be between 1 and {max}"
            ),
            Self::QueueFull => formatter.write_str("too many pending tasks; try again shortly"),
            Self::WorkersStopped => formatter.write_str("background workers have stopped"),
            Self::EpochsExhausted => formatter.write_str("request epochs exhausted; restart Logsy"),
            Self::WorkerSpawn(error) => write!(formatter, "cannot start a worker thread: {error}"),
        }
    }
}

impl Error for OrchestratorError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::WorkerSpawn(error) => Some(error),
            Self::InvalidConfig { .. }
            | Self::QueueFull
            | Self::WorkersStopped
            | Self::EpochsExhausted => None,
        }
    }
}
