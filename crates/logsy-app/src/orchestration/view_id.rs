/// Identifies a view that issues requests, such as one log tab's index or one
/// search panel. At most one request per view is current; see
/// [`Orchestrator::submit`](crate::Orchestrator::submit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewId(u64);

impl ViewId {
    /// Wraps an identifier assigned by the UI.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the raw identifier.
    pub const fn get(self) -> u64 {
        self.0
    }
}
