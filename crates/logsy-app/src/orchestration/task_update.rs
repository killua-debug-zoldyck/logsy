use crate::{Progress, RequestEpoch, TaskOutcome, ViewId};

/// A message from a task to the orchestrator's owner, tagged with the request
/// it belongs to.
#[derive(Debug, PartialEq, Eq)]
pub struct TaskUpdate<T> {
    /// The view that issued the request.
    pub view: ViewId,
    /// The request's epoch.
    pub epoch: RequestEpoch,
    /// What happened.
    pub kind: UpdateKind<T>,
}

/// The content of a [`TaskUpdate`].
#[derive(Debug, PartialEq, Eq)]
pub enum UpdateKind<T> {
    /// The task reported progress. Reports may be dropped when the update
    /// queue is full; a later report supersedes them.
    Progress(Progress),
    /// Part of the result, such as a batch of search matches, delivered
    /// before the task ends so a view can show results progressively. Partial
    /// results arrive in the order they were sent, before the final update,
    /// and are never dropped while the orchestrator runs.
    Partial(T),
    /// The task ended. This is always the last update of a request and is
    /// never dropped while the orchestrator runs.
    Finished(TaskOutcome<T>),
}
