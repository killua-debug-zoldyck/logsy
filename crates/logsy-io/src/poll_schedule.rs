use std::time::{Duration, Instant};

use crate::PollConfig;

/// When one source is next polled: at most every `min_interval` while it
/// changes, doubling up to `max_interval` while it stays idle, and at once
/// after a notification.
///
/// The caller passes the current time, so the schedule is deterministic and
/// testable; it never reads the clock itself.
#[derive(Clone, Copy, Debug)]
pub struct PollSchedule {
    min: Duration,
    max: Duration,
    interval: Duration,
    next_due: Instant,
}

impl PollSchedule {
    /// A schedule due at `now`.
    pub fn new(config: &PollConfig, now: Instant) -> Self {
        Self {
            min: config.min_interval(),
            max: config.max_interval(),
            interval: config.min_interval(),
            next_due: now,
        }
    }

    /// Whether the source should be polled at `now`.
    pub fn is_due(&self, now: Instant) -> bool {
        now >= self.next_due
    }

    /// When the source is next due.
    pub fn next_due(&self) -> Instant {
        self.next_due
    }

    /// Records a poll at `now`: after a change the next poll is the minimum
    /// interval away; after an idle poll the interval doubles, up to the
    /// maximum.
    pub fn record(&mut self, now: Instant, changed: bool) {
        self.interval = if changed {
            self.min
        } else {
            self.interval.saturating_mul(2).min(self.max)
        };
        self.next_due = now + self.interval;
    }

    /// Makes the source due at `now`, for a change notification.
    pub fn notify(&mut self, now: Instant) {
        self.next_due = self.next_due.min(now);
    }
}
