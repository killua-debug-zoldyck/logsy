use std::error::Error;
use std::fmt;
use std::time::Duration;

use logsy_model::MAX_REORDER_WINDOW_MS;

/// Default reorder window: events up to this far behind the latest one
/// of their source are re-sorted silently. Five seconds covers the
/// scheduling jitter of typical multi-threaded loggers and `log-gen`'s
/// default disorder. **Provisional until a benchmark** sets it from fixtures.
pub const DEFAULT_REORDER_WINDOW: Duration = Duration::from_secs(5);

/// Largest configurable reorder window, 24 hours. Its length is
/// `logsy-model`'s `MAX_REORDER_WINDOW_MS`, against which `settings.toml` is
/// checked.
pub const MAX_REORDER_WINDOW: Duration = Duration::from_millis(MAX_REORDER_WINDOW_MS);

/// Default most events the merge holds before releasing the earliest. It
/// bounds memory when sources are dense within the window. **Provisional
/// until a benchmark** confirms it.
pub const DEFAULT_MAX_BUFFERED_EVENTS: usize = 100_000;

/// Largest configurable buffer.
pub const MAX_BUFFERED_EVENTS_CEILING: usize = 10_000_000;

/// How far behind the latest event of its source an event may be and still
/// be re-sorted silently. Zero re-sorts nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReorderWindow(Duration);

impl ReorderWindow {
    /// A window of `duration`.
    ///
    /// # Errors
    ///
    /// Returns [`MergeConfigError`] above [`MAX_REORDER_WINDOW`].
    pub fn new(duration: Duration) -> Result<Self, MergeConfigError> {
        if duration <= MAX_REORDER_WINDOW {
            Ok(Self(duration))
        } else {
            Err(MergeConfigError::WindowTooLarge {
                requested: duration,
                max: MAX_REORDER_WINDOW,
            })
        }
    }

    /// The window's length.
    pub fn duration(self) -> Duration {
        self.0
    }
}

impl Default for ReorderWindow {
    fn default() -> Self {
        Self(DEFAULT_REORDER_WINDOW)
    }
}

/// Validated settings of a [`ChronologicalMerge`](crate::ChronologicalMerge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeConfig {
    window: ReorderWindow,
    max_buffered_events: usize,
}

impl MergeConfig {
    /// A merge with `window` holding at most `max_buffered_events` events.
    ///
    /// # Errors
    ///
    /// Returns [`MergeConfigError`] if `max_buffered_events` is zero or
    /// above [`MAX_BUFFERED_EVENTS_CEILING`].
    pub fn new(
        window: ReorderWindow,
        max_buffered_events: usize,
    ) -> Result<Self, MergeConfigError> {
        if (1..=MAX_BUFFERED_EVENTS_CEILING).contains(&max_buffered_events) {
            Ok(Self {
                window,
                max_buffered_events,
            })
        } else {
            Err(MergeConfigError::InvalidBuffer {
                requested: max_buffered_events,
                max: MAX_BUFFERED_EVENTS_CEILING,
            })
        }
    }

    /// The reorder window.
    pub fn window(&self) -> ReorderWindow {
        self.window
    }

    /// The most events held at once.
    pub fn max_buffered_events(&self) -> usize {
        self.max_buffered_events
    }
}

impl Default for MergeConfig {
    fn default() -> Self {
        Self {
            window: ReorderWindow::default(),
            max_buffered_events: DEFAULT_MAX_BUFFERED_EVENTS,
        }
    }
}

/// An invalid merge setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MergeConfigError {
    /// The reorder window is above the maximum.
    WindowTooLarge {
        /// The requested window.
        requested: Duration,
        /// The maximum.
        max: Duration,
    },
    /// The buffer size is zero or above the ceiling.
    InvalidBuffer {
        /// The requested size.
        requested: usize,
        /// The ceiling.
        max: usize,
    },
}

impl fmt::Display for MergeConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowTooLarge { requested, max } => write!(
                formatter,
                "invalid reorder window of {requested:?}: it must be at most {max:?}"
            ),
            Self::InvalidBuffer { requested, max } => write!(
                formatter,
                "invalid merge buffer of {requested} events: it must be between 1 and {max}"
            ),
        }
    }
}

impl Error for MergeConfigError {}
