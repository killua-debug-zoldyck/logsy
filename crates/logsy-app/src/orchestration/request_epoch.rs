/// A number the orchestrator increases with every accepted request (see the
/// glossary). A later request always has a greater epoch, so a result tagged
/// with an older epoch than its view's current one is stale.
///
/// Not to be confused with a file generation, which rejects results about
/// replaced files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestEpoch(u64);

impl RequestEpoch {
    /// The epoch before any request.
    pub(crate) const ZERO: Self = Self(0);

    /// Returns the raw epoch number.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The following epoch, or `None` once `u64` is exhausted.
    pub(crate) const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }
}
