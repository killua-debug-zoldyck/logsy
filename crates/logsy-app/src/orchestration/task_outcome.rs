/// How a task ended.
#[derive(Debug, PartialEq, Eq)]
pub enum TaskOutcome<T> {
    /// The task produced a result. Engine errors travel inside `T`, for
    /// example as a `Result`.
    Completed(T),
    /// The task stopped because it was cancelled, or was cancelled before it
    /// started and never ran. Cancellation is a normal outcome, not an error.
    Cancelled,
    /// The task panicked. The panic message went to the panic hook (standard
    /// error); the worker thread survives and runs later tasks.
    Panicked,
}
