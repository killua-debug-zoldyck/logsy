/// Whether a followed source can currently be read, for the view to
/// show next to the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceStatus {
    /// The last poll succeeded (the path may still be missing, which is a
    /// normal event, not a failure).
    Connected,
    /// The last `failures` polls in a row failed, for example because a
    /// network share is unreachable or access was denied; it is being
    /// retried.
    Retrying {
        /// Consecutive failed polls.
        failures: u32,
    },
    /// The source failed as many consecutive polls as its retry policy
    /// allows and is no longer retried until the user asks
    /// ([`SourceMonitor::retry`](crate::SourceMonitor::retry)). Only a
    /// monitor disconnects a source.
    Disconnected {
        /// Consecutive failed polls.
        failures: u32,
    },
}
