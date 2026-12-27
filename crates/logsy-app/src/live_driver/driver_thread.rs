use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use logsy_io::{
    FollowEvent, FollowedSource, PollConfig, PositionedReader, ResetReason, RetryPolicy,
    SourceMonitor,
};
use logsy_model::{FileGeneration, SourceId};

use super::command::{Command, NewSource};
use super::driver::Published;
use super::folder_watches::FolderWatches;
use crate::{Availability, LiveSource, SourceNow, UpdateSignal};

/// The longest sleep. Without sources only a command ends it.
const LONGEST_SLEEP: Duration = Duration::from_secs(60);

/// What the thread owns. Files are read here, without a lock.
pub(super) struct DriverThread {
    monitor: SourceMonitor,
    sources: BTreeMap<SourceId, Followed>,
    folders: FolderWatches,
    commands: Receiver<Command>,
    published: Arc<Published>,
    signal: Arc<UpdateSignal>,
}

struct Followed {
    live: LiveSource,
    /// The file of `live`'s generation.
    reader: Arc<PositionedReader>,
    /// The generation that `reader` has open.
    reader_of: FileGeneration,
    reset: Option<ResetReason>,
    /// What the window was told last.
    published: Availability,
    /// Why events were refused. The source is not read further then.
    broken: Option<String>,
}

impl DriverThread {
    pub(super) fn new(
        config: PollConfig,
        retry: RetryPolicy,
        commands: Receiver<Command>,
        sender: SyncSender<Command>,
        published: Arc<Published>,
        signal: Arc<UpdateSignal>,
    ) -> Self {
        Self {
            monitor: SourceMonitor::with_retry_policy(config, retry),
            sources: BTreeMap::new(),
            folders: FolderWatches::new(sender),
            commands,
            published,
            signal,
        }
    }

    pub(super) fn run(mut self) {
        loop {
            let sleep = self.monitor.next_due().map_or(LONGEST_SLEEP, |due| {
                due.saturating_duration_since(Instant::now())
            });
            match self.commands.recv_timeout(sleep) {
                Ok(command) => self.obey(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            while let Ok(command) = self.commands.try_recv() {
                self.obey(command);
            }
            if self.published.stop.is_cancelled() {
                break;
            }
            self.tick();
        }
        self.folders.stop();
    }

    fn obey(&mut self, command: Command) {
        let now = Instant::now();
        match command {
            Command::Add(new) => self.add(*new, now),
            Command::Remove(source) => {
                self.monitor.remove(source);
                self.sources.remove(&source);
                self.folders.remove(source);
                self.publish(|sources| {
                    sources.remove(&source);
                });
            }
            Command::Retry(source) => self.monitor.retry(source, now),
            Command::FolderChanged(folder, change) => {
                for source in self.folders.sources_of(&folder, &change) {
                    self.monitor.notify(source, now);
                }
            }
            Command::Wake => {}
        }
    }

    fn add(&mut self, new: NewSource, now: Instant) {
        let NewSource {
            source,
            reader,
            choice,
            generation,
            interval,
        } = new;
        let follower = reader
            .try_clone()
            .and_then(|own| FollowedSource::resume(own, choice, generation));
        let follower = match follower {
            Ok(follower) => follower,
            Err(error) => {
                // Its tab has the file open, so it exists; there is nothing
                // to show but the reason.
                eprintln!("logsy: cannot follow {}: {error}", reader.path().display());
                return;
            }
        };
        let live = LiveSource::new(source, generation, interval, follower.encoding());
        self.folders.add(source, reader.path());
        self.monitor.add(source, follower, now);
        let followed = Followed {
            live,
            reader,
            reader_of: generation,
            reset: None,
            published: Availability::Live,
            broken: None,
        };
        self.sources.insert(source, followed);
        self.publish_sources(&[(source, None)]);
    }

    /// Reads what is due, and tells the window if anything changed.
    fn tick(&mut self) {
        let sources = &mut self.sources;
        let stop = &self.published.stop;
        let reports = self
            .monitor
            .tick_unless(Instant::now(), stop, |source, event| {
                if let Some(followed) = sources.get_mut(&source) {
                    followed.take(&event);
                }
            });
        let mut changed = Vec::new();
        for report in reports {
            let Some(followed) = self.sources.get_mut(&report.source) else {
                continue;
            };
            followed.live.view_mut().record(&report);
            let is_news = followed.published != followed.live.view().availability();
            match &report.result {
                Ok(outcome) => {
                    if outcome.budget_exhausted {
                        // There is more to read, as when a large file is
                        // indexed for the first time. The others had their
                        // turn and get the next one too.
                        self.monitor.notify(report.source, Instant::now());
                    }
                    if outcome.changed || is_news {
                        changed.push((report.source, None));
                    }
                }
                Err(error) => changed.push((report.source, Some(error.to_string()))),
            }
        }
        if !changed.is_empty() {
            self.publish_sources(&changed);
        }
    }

    /// Hands the state of `changed` to the window, each with its problem.
    fn publish_sources(&mut self, changed: &[(SourceId, Option<String>)]) {
        let mut states = Vec::new();
        for (source, problem) in changed {
            let Some(followed) = self.sources.get_mut(source) else {
                continue;
            };
            let follower = self.monitor.follower(*source);
            if let Some(state) = followed.state(follower, problem.clone()) {
                states.push((*source, state));
            }
        }
        self.publish(|sources| sources.extend(states));
    }

    /// Changes what is published. The lock is held for this only.
    fn publish(&self, change: impl FnOnce(&mut BTreeMap<SourceId, SourceNow>)) {
        // Nobody panics with the lock: it only guards moves of values.
        if let Ok(mut sources) = self.published.sources.lock() {
            change(&mut sources);
        }
        self.published.version.fetch_add(1, Ordering::Release);
        self.signal.updated();
    }
}

impl Followed {
    fn take(&mut self, event: &FollowEvent<'_>) {
        if self.broken.is_some() {
            return;
        }
        if let FollowEvent::Reset { reason, .. } = event {
            self.reset = Some(*reason);
        }
        if let Err(error) = self.live.follow(event) {
            self.broken = Some(error.to_string());
        }
    }

    /// What the window sees. `None` while the file of a new generation cannot
    /// be handed over; the next round tries again.
    fn state(
        &mut self,
        follower: Option<&FollowedSource>,
        problem: Option<String>,
    ) -> Option<SourceNow> {
        let generation = self.live.index().generation();
        let lines = self.live.index().index(generation).ok()?;
        let follower = follower?;
        if self.reader_of != generation {
            self.reader = Arc::new(follower.reader().try_clone().ok()?);
            self.reader_of = generation;
        }
        self.published = self.live.view().availability();
        let source_len = self.reader.current_len().unwrap_or(0);
        Some(SourceNow {
            index: self.live.index().clone(),
            reader: Arc::clone(&self.reader),
            source_len: source_len.max(lines.indexed_bytes()),
            indexed_bytes: lines.indexed_bytes(),
            line_count: lines.line_count(),
            live: *self.live.view(),
            reset: self.reset,
            problem: self.broken.clone().or(problem),
        })
    }
}
