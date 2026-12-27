use std::time::Instant;

use logsy_model::{CancellationToken, SourceId};

use crate::reconcile::reconcile_unless;
use crate::{
    FollowEvent, FollowedSource, PollConfig, PollSchedule, ReadError, ReconcileOutcome,
    RetryPolicy, SourceStatus,
};

/// One source's result from a [`SourceMonitor::tick`].
#[derive(Debug)]
pub struct MonitorReport {
    /// The source.
    pub source: SourceId,
    /// What its reconcile did, or why it failed.
    pub result: Result<ReconcileOutcome, ReadError>,
    /// The source's status after the reconcile, for the view to show.
    pub status: SourceStatus,
}

/// Keeps several followed sources up to date by bounded polling, with
/// change notifications as hints, and retries sources that become
/// unreachable with bounded backoff.
///
/// Each source has its own [`PollSchedule`]. A [`tick`](Self::tick)
/// reconciles every source that is due: active sources every minimum
/// interval, idle ones backing off to the maximum, so a change that no
/// notification reported is found within the maximum interval. A
/// notification ([`notify`](Self::notify)) makes its source due at once;
/// when the notifier lost track of which files changed (for example its
/// buffer overflowed), [`notify_all`](Self::notify_all) makes every source
/// due. Each reconcile reads at most the configured budget, so one busy
/// source cannot starve the others.
///
/// # Unreachable sources
///
/// A source whose reconcile fails (a disconnected or slow network share,
/// access denied) becomes [`SourceStatus::Retrying`]: its next attempt
/// waits as the [`RetryPolicy`] says, notifications do not hasten it, and
/// each tick makes **at most one** retry attempt (the most overdue), so a
/// share whose calls hang costs at most one such call per tick while the
/// other sources keep their schedule. After the policy's maximum attempts
/// it is [`SourceStatus::Disconnected`] and not retried until
/// [`retry`](Self::retry). Every report carries the source's status.
///
/// The caller supplies the time and decides how to wait until
/// [`next_due`](Self::next_due): the monitor itself never sleeps or spawns
/// threads. It must run on a background thread, never the UI thread: a
/// single read of a slow share can block for as long as Windows' SMB
/// timeouts allow, and that one call is the longest a tick can take for
/// an unreachable source.
#[derive(Debug)]
pub struct SourceMonitor {
    config: PollConfig,
    retry: RetryPolicy,
    sources: Vec<Monitored>,
}

#[derive(Debug)]
struct Monitored {
    id: SourceId,
    follower: FollowedSource,
    schedule: PollSchedule,
    /// When a failing source is next attempted.
    retry_at: Option<Instant>,
    disconnected: bool,
}

impl Monitored {
    fn status(&self) -> SourceStatus {
        match (self.disconnected, self.follower.status()) {
            (
                true,
                SourceStatus::Retrying { failures } | SourceStatus::Disconnected { failures },
            ) => SourceStatus::Disconnected { failures },
            (_, status) => status,
        }
    }

    fn next_due(&self) -> Option<Instant> {
        if self.disconnected {
            return None;
        }
        Some(self.retry_at.unwrap_or_else(|| self.schedule.next_due()))
    }
}

impl SourceMonitor {
    /// A monitor with no sources and the default [`RetryPolicy`].
    pub fn new(config: PollConfig) -> Self {
        Self::with_retry_policy(config, RetryPolicy::default())
    }

    /// A monitor with no sources that retries failing sources by `retry`.
    pub fn with_retry_policy(config: PollConfig, retry: RetryPolicy) -> Self {
        Self {
            config,
            retry,
            sources: Vec::new(),
        }
    }

    /// Starts monitoring `follower` as `id`, due at `now`. A source already
    /// monitored as `id` is replaced.
    pub fn add(&mut self, id: SourceId, follower: FollowedSource, now: Instant) {
        self.remove(id);
        self.sources.push(Monitored {
            id,
            follower,
            schedule: PollSchedule::new(&self.config, now),
            retry_at: None,
            disconnected: false,
        });
    }

    /// Stops monitoring `id` and returns its follower, if it was monitored.
    pub fn remove(&mut self, id: SourceId) -> Option<FollowedSource> {
        let index = self.sources.iter().position(|source| source.id == id)?;
        Some(self.sources.remove(index).follower)
    }

    /// What follows `id`, if it is monitored: its current file.
    pub fn follower(&self, id: SourceId) -> Option<&FollowedSource> {
        let source = self.sources.iter().find(|source| source.id == id)?;
        Some(&source.follower)
    }

    /// The status of `id`, or `None` if it is not monitored.
    pub fn status(&self, id: SourceId) -> Option<SourceStatus> {
        self.sources
            .iter()
            .find(|source| source.id == id)
            .map(Monitored::status)
    }

    /// A notification that `id` may have changed: it is due at `now`. A
    /// failing source's retries keep their backoff: while it fails, only
    /// its retry time counts.
    pub fn notify(&mut self, id: SourceId, now: Instant) {
        if let Some(source) = self.sources.iter_mut().find(|source| source.id == id) {
            source.schedule.notify(now);
        }
    }

    /// A notification that any source may have changed: all are due at
    /// `now`, except failing ones, as for [`notify`](Self::notify).
    pub fn notify_all(&mut self, now: Instant) {
        for source in &mut self.sources {
            source.schedule.notify(now);
        }
    }

    /// The user asks to try `id` again at `now`, for example from a
    /// "Retry" button: a disconnected or retrying source gets one attempt
    /// at `now` (and is disconnected again if it fails while at or beyond
    /// its maximum attempts); a connected one is polled at `now`.
    pub fn retry(&mut self, id: SourceId, now: Instant) {
        let Some(source) = self.sources.iter_mut().find(|source| source.id == id) else {
            return;
        };
        if source.disconnected || source.retry_at.is_some() {
            source.disconnected = false;
            source.retry_at = Some(now);
        } else {
            source.schedule.notify(now);
        }
    }

    /// When the next source is due, or `None` without sources that are not
    /// disconnected.
    pub fn next_due(&self) -> Option<Instant> {
        self.sources.iter().filter_map(Monitored::next_due).min()
    }

    /// Reconciles every connected source due at `now`, and at most one
    /// failing source due for a retry (the most overdue), in the order they
    /// were added, passing each event with its source to `visit`, and
    /// reports each reconciled source with its status.
    pub fn tick(
        &mut self,
        now: Instant,
        visit: impl FnMut(SourceId, FollowEvent<'_>),
    ) -> Vec<MonitorReport> {
        self.tick_unless(now, &CancellationToken::new(), visit)
    }

    /// [`tick`](Self::tick), but reads nothing more once `cancel` is
    /// cancelled, so that a program can close in the middle of it. One read
    /// that has begun is finished. Nothing is lost: what was not read is read
    /// by a later tick.
    pub fn tick_unless(
        &mut self,
        now: Instant,
        cancel: &CancellationToken,
        mut visit: impl FnMut(SourceId, FollowEvent<'_>),
    ) -> Vec<MonitorReport> {
        let retry_index = self
            .sources
            .iter()
            .enumerate()
            .filter(|(_, source)| !source.disconnected)
            .filter_map(|(index, source)| Some((source.retry_at?, index)))
            .filter(|(at, _)| *at <= now)
            .min()
            .map(|(_, index)| index);
        let budget = self.config.max_polls_per_reconcile();
        let policy = self.retry;
        let mut reports = Vec::new();
        for (index, source) in self.sources.iter_mut().enumerate() {
            let due = match source.retry_at {
                Some(_) => retry_index == Some(index),
                None => !source.disconnected && source.schedule.is_due(now),
            };
            if !due {
                continue;
            }
            if cancel.is_cancelled() {
                break;
            }
            let id = source.id;
            let result = reconcile_unless(&mut source.follower, budget, cancel, |event| {
                visit(id, event)
            });
            if let Ok(outcome) = &result {
                source.retry_at = None;
                source
                    .schedule
                    .record(now, outcome.changed || outcome.budget_exhausted);
            } else {
                // A failed poll always leaves the follower retrying.
                let failures = match source.follower.status() {
                    SourceStatus::Retrying { failures }
                    | SourceStatus::Disconnected { failures } => failures,
                    SourceStatus::Connected => 1,
                };
                if failures >= policy.max_attempts() {
                    source.retry_at = None;
                    source.disconnected = true;
                } else {
                    source.retry_at = Some(now + policy.delay_after(failures));
                }
            }
            reports.push(MonitorReport {
                source: id,
                result,
                status: source.status(),
            });
        }
        reports
    }
}
