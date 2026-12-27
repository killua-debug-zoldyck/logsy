use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A shared flag that asks a task to stop.
///
/// The orchestrator creates one per request and engines accept it, so a
/// replaced or cancelled request stops at the engine's next check (ADR 0002:
/// the token moves here when the first engine needs it, which search did).
/// Cancellation is cooperative: a task checks
/// [`is_cancelled`](Self::is_cancelled) at bounded intervals (per chunk or per
/// partition, ADR 0002), so its cancellation latency is bounded by that
/// interval. Clones share one flag. Once cancelled, a token stays cancelled.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl CancellationToken {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks every holder of this token to stop.
    pub fn cancel(&self) {
        // Release pairs with the Acquire load so that anything written before
        // cancelling is visible to a task that observes the flag.
        self.cancelled.store(true, Ordering::Release);
    }

    /// Whether [`cancel`](Self::cancel) has been called on this token or a
    /// clone of it.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}
