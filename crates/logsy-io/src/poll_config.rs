use std::error::Error;
use std::fmt;
use std::time::Duration;

/// Default shortest wait between two polls of one source: how quickly a
/// change appears without a notification while the source is active.
/// **Provisional until a benchmark** confirms it.
pub const DEFAULT_MIN_POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Default longest wait between two polls of an idle source, which bounds
/// how late a missed notification is reconciled. **Provisional until
/// a benchmark** confirms it.
pub const DEFAULT_MAX_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// Default most reads per source in one reconcile, which bounds the work
/// (at most this many read limits of bytes) before other sources get a
/// turn. **Provisional until a benchmark** confirms it.
pub const DEFAULT_MAX_POLLS_PER_RECONCILE: u32 = 64;

/// Shortest configurable interval: polling more often would cost CPU and
/// I/O for no visible benefit.
pub const MIN_POLL_INTERVAL_FLOOR: Duration = Duration::from_millis(10);

/// Longest configurable interval.
pub const MAX_POLL_INTERVAL_CEILING: Duration = Duration::from_secs(60);

/// Largest configurable read budget per reconcile.
pub const MAX_POLLS_PER_RECONCILE_CEILING: u32 = 1024;

/// Validated limits for polling sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollConfig {
    min_interval: Duration,
    max_interval: Duration,
    max_polls_per_reconcile: u32,
}

impl PollConfig {
    /// Polls at least `min_interval` apart, backing off to `max_interval`
    /// while a source is idle, reading at most `max_polls_per_reconcile`
    /// times per reconcile.
    ///
    /// # Errors
    ///
    /// Returns [`PollConfigError`] if `min_interval` is below
    /// [`MIN_POLL_INTERVAL_FLOOR`], `max_interval` is below `min_interval`
    /// or above [`MAX_POLL_INTERVAL_CEILING`], or the budget is zero or
    /// above [`MAX_POLLS_PER_RECONCILE_CEILING`].
    pub fn new(
        min_interval: Duration,
        max_interval: Duration,
        max_polls_per_reconcile: u32,
    ) -> Result<Self, PollConfigError> {
        if min_interval < MIN_POLL_INTERVAL_FLOOR
            || max_interval < min_interval
            || max_interval > MAX_POLL_INTERVAL_CEILING
        {
            return Err(PollConfigError::InvalidIntervals {
                min_interval,
                max_interval,
            });
        }
        if !(1..=MAX_POLLS_PER_RECONCILE_CEILING).contains(&max_polls_per_reconcile) {
            return Err(PollConfigError::InvalidBudget {
                requested: max_polls_per_reconcile,
            });
        }
        Ok(Self {
            min_interval,
            max_interval,
            max_polls_per_reconcile,
        })
    }

    /// The shortest wait between polls of one source.
    pub fn min_interval(&self) -> Duration {
        self.min_interval
    }

    /// The longest wait between polls of an idle source.
    pub fn max_interval(&self) -> Duration {
        self.max_interval
    }

    /// The most reads per source in one reconcile.
    pub fn max_polls_per_reconcile(&self) -> u32 {
        self.max_polls_per_reconcile
    }
}

impl Default for PollConfig {
    fn default() -> Self {
        Self {
            min_interval: DEFAULT_MIN_POLL_INTERVAL,
            max_interval: DEFAULT_MAX_POLL_INTERVAL,
            max_polls_per_reconcile: DEFAULT_MAX_POLLS_PER_RECONCILE,
        }
    }
}

/// An invalid [`PollConfig`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PollConfigError {
    /// The intervals are out of range or out of order.
    InvalidIntervals {
        /// The requested shortest interval.
        min_interval: Duration,
        /// The requested longest interval.
        max_interval: Duration,
    },
    /// The read budget is zero or above the ceiling.
    InvalidBudget {
        /// The requested budget.
        requested: u32,
    },
}

impl fmt::Display for PollConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIntervals {
                min_interval,
                max_interval,
            } => write!(
                formatter,
                "invalid polling intervals {min_interval:?} to {max_interval:?}: the shortest must \
                 be at least {MIN_POLL_INTERVAL_FLOOR:?}, the longest at most \
                 {MAX_POLL_INTERVAL_CEILING:?} and not shorter than the shortest"
            ),
            Self::InvalidBudget { requested } => write!(
                formatter,
                "invalid read budget of {requested} per reconcile: it must be between 1 and \
                 {MAX_POLLS_PER_RECONCILE_CEILING}"
            ),
        }
    }
}

impl Error for PollConfigError {}
