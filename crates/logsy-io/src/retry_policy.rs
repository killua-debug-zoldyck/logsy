use std::error::Error;
use std::fmt;
use std::time::Duration;

/// Default wait before the first retry of a source whose poll failed (for
/// example a disconnected network share). **Provisional until benchmarked.**
pub const DEFAULT_RETRY_INITIAL_DELAY: Duration = Duration::from_secs(1);

/// Default longest wait between two retries. **Provisional until benchmarked.**
pub const DEFAULT_RETRY_MAX_DELAY: Duration = Duration::from_secs(30);

/// Default number of consecutive failed polls after which a source is
/// disconnected and no longer retried on its own: with the default delays
/// about 15 s after the first failure (1 + 2 + 4 + 8 s). **Provisional
/// until benchmarked.**
pub const DEFAULT_MAX_RETRY_ATTEMPTS: u32 = 5;

/// Shortest configurable retry delay.
pub const MIN_RETRY_DELAY_FLOOR: Duration = Duration::from_millis(10);

/// Longest configurable retry delay.
pub const MAX_RETRY_DELAY_CEILING: Duration = Duration::from_secs(600);

/// Most configurable attempts.
pub const MAX_RETRY_ATTEMPTS_CEILING: u32 = 100;

/// Validated, bounded retries of a source whose polls fail: after
/// failure `n` the next attempt waits `initial_delay · 2^(n−1)`, at most
/// `max_delay`, and after `max_attempts` consecutive failures the source is
/// disconnected until the user retries it. Retries are never infinite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicy {
    initial_delay: Duration,
    max_delay: Duration,
    max_attempts: u32,
}

impl RetryPolicy {
    /// A policy waiting `initial_delay` after the first failure, doubling
    /// up to `max_delay`, and giving up after `max_attempts` failures.
    ///
    /// # Errors
    ///
    /// Returns a [`RetryPolicyError`] if a delay is outside
    /// `MIN_RETRY_DELAY_FLOOR..=MAX_RETRY_DELAY_CEILING`, `max_delay` is
    /// below `initial_delay`, or `max_attempts` is outside
    /// `1..=MAX_RETRY_ATTEMPTS_CEILING`.
    pub fn new(
        initial_delay: Duration,
        max_delay: Duration,
        max_attempts: u32,
    ) -> Result<Self, RetryPolicyError> {
        let delays = MIN_RETRY_DELAY_FLOOR..=MAX_RETRY_DELAY_CEILING;
        if !delays.contains(&initial_delay) || !delays.contains(&max_delay) {
            return Err(RetryPolicyError(
                "retry delays must be from 10 ms to 10 minutes",
            ));
        }
        if max_delay < initial_delay {
            return Err(RetryPolicyError(
                "the longest retry delay must not be shorter than the first",
            ));
        }
        if !(1..=MAX_RETRY_ATTEMPTS_CEILING).contains(&max_attempts) {
            return Err(RetryPolicyError(
                "the number of retry attempts must be from 1 to 100",
            ));
        }
        Ok(Self {
            initial_delay,
            max_delay,
            max_attempts,
        })
    }

    /// The wait after the first failure.
    pub fn initial_delay(&self) -> Duration {
        self.initial_delay
    }

    /// The longest wait between attempts.
    pub fn max_delay(&self) -> Duration {
        self.max_delay
    }

    /// Consecutive failures after which a source is disconnected.
    pub fn max_attempts(&self) -> u32 {
        self.max_attempts
    }

    /// The wait before the next attempt after `failures` consecutive
    /// failures (at least one).
    pub fn delay_after(&self, failures: u32) -> Duration {
        let doublings = failures.saturating_sub(1).min(31);
        self.initial_delay
            .saturating_mul(1 << doublings)
            .min(self.max_delay)
    }
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            initial_delay: DEFAULT_RETRY_INITIAL_DELAY,
            max_delay: DEFAULT_RETRY_MAX_DELAY,
            max_attempts: DEFAULT_MAX_RETRY_ATTEMPTS,
        }
    }
}

/// Why a retry policy was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicyError(&'static str);

impl fmt::Display for RetryPolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Error for RetryPolicyError {}
