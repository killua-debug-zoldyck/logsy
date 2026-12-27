/// How far a task has got, in units the task chooses (for example bytes
/// indexed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Units done so far.
    pub completed: u64,
    /// Total units, when known. A growing source may not have a final total.
    pub total: Option<u64>,
}
