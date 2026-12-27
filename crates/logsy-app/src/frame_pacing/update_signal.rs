use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

/// Tells the UI thread that shared state changed, waking it at most once per
/// frame however many worker threads report changes.
///
/// A worker changes the shared state first and then calls
/// [`updated`](Self::updated). The UI thread, when it draws, calls
/// [`take`](Self::take) first and then reads the state. An update is
/// therefore either in the frame being drawn or causes the next wake; none is
/// lost. Together with [`FramePacer`](crate::FramePacer), which lets `take`
/// happen once per refresh period, that is at most one wake per period.
pub struct UpdateSignal {
    pending: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl UpdateSignal {
    /// A signal that calls `wake` to make the UI loop look at it. `wake` runs
    /// on the reporting thread and must return at once; with a UI toolkit it
    /// is the toolkit's thread-safe repaint request.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            pending: AtomicBool::new(false),
            wake: Box::new(wake),
        }
    }

    /// Reports that shared state was changed. Wakes the UI unless an earlier
    /// update is still waiting for its frame.
    pub fn updated(&self) {
        // AcqRel: a `take` that reads this value, directly or through later
        // updates, also sees the state changed before it.
        if !self.pending.swap(true, Ordering::AcqRel) {
            (self.wake)();
        }
    }

    /// Whether an update waits for its frame.
    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }

    /// Starts a frame: returns whether an update was waiting, and lets the
    /// next one wake the UI again. Read the shared state after this call,
    /// never before it.
    pub fn take(&self) -> bool {
        self.pending.swap(false, Ordering::AcqRel)
    }
}

impl fmt::Debug for UpdateSignal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UpdateSignal")
            .field("pending", &self.is_pending())
            .finish_non_exhaustive()
    }
}
