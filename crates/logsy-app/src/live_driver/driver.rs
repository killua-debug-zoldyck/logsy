use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use logsy_index::CheckpointInterval;
use logsy_io::{PollConfig, RetryPolicy};
use logsy_model::{CancellationToken, SourceId};

use super::command::{Command, NewSource};
use super::driver_thread::DriverThread;
use crate::{SessionSource, SourceNow, UpdateSignal};

/// Commands that can wait for the thread. More wait on the caller's side, so
/// none is lost and nobody waits.
pub const COMMAND_QUEUE_CAPACITY: usize = 64;

/// What the thread tells the window.
#[derive(Default)]
pub(super) struct Published {
    pub(super) sources: Mutex<BTreeMap<SourceId, SourceNow>>,
    /// Raised with every change, so that the window copies only news.
    pub(super) version: AtomicU64,
    /// Also ends a round of reads that has begun.
    pub(super) stop: CancellationToken,
}

/// Follows every open source on one thread of its own: reads what was
/// appended, extends the line index, and notices rotation, truncation and
/// sources that cannot be read (`logsy_io::SourceMonitor`).
///
/// Its methods never wait for the thread. The lock between them is held only
/// to copy or to replace a [`SourceNow`], never while a file is read.
///
/// One thread serves all sources, so a read that Windows does not finish, as on
/// a share that went away, holds up the others for as long as Windows takes.
/// The monitor tries such a source at most once in a round.
pub struct LiveDriver {
    commands: SyncSender<Command>,
    /// Commands that found the queue full, oldest first.
    backlog: VecDeque<Command>,
    published: Arc<Published>,
    signal: Arc<UpdateSignal>,
    thread: Option<JoinHandle<()>>,
    seen: u64,
}

impl LiveDriver {
    /// Starts the thread, which looks at files as `config` says and tries
    /// one that cannot be read again as `retry` says. `signal` is told when
    /// something visible changed.
    ///
    /// # Errors
    ///
    /// Returns the operating system's error if the thread cannot be started.
    pub fn start(
        config: PollConfig,
        retry: RetryPolicy,
        signal: Arc<UpdateSignal>,
    ) -> io::Result<Self> {
        let (commands, received) = sync_channel(COMMAND_QUEUE_CAPACITY);
        let published = Arc::new(Published::default());
        let thread = DriverThread::new(
            config,
            retry,
            received,
            commands.clone(),
            Arc::clone(&published),
            Arc::clone(&signal),
        );
        let thread = thread::Builder::new()
            .name("logsy-live".to_owned())
            .spawn(move || thread.run())?;
        Ok(Self {
            commands,
            backlog: VecDeque::new(),
            published,
            signal,
            thread: Some(thread),
            seen: 0,
        })
    }

    /// Follows `source` from its start. Does nothing if it is not open.
    pub fn add(&mut self, source: &SessionSource, interval: CheckpointInterval) {
        if let Some(file) = source.file() {
            self.send(Command::Add(Box::new(NewSource {
                source: source.id(),
                reader: Arc::clone(&file.reader),
                choice: source.choice(),
                generation: file.generation,
                interval,
            })));
        }
    }

    /// Stops following `source` and releases its file.
    pub fn remove(&mut self, source: SourceId) {
        self.send(Command::Remove(source));
    }

    /// Tries a source that cannot be read again, now.
    pub fn retry(&mut self, source: SourceId) {
        self.send(Command::Retry(source));
    }

    /// Passes on commands that had to wait. Call it in every frame.
    ///
    /// # Errors
    ///
    /// Returns [`LiveDriverStopped`] if the thread ended by a fault: nothing
    /// is followed any more.
    pub fn pump(&mut self) -> Result<(), LiveDriverStopped> {
        let waiting = std::mem::take(&mut self.backlog);
        for command in waiting {
            self.send(command);
        }
        if !self.backlog.is_empty() {
            // The thread is busy: look again in the next frame.
            self.signal.updated();
        }
        let ended = self.thread.as_ref().is_none_or(JoinHandle::is_finished);
        if ended || self.published.sources.is_poisoned() {
            return Err(LiveDriverStopped);
        }
        Ok(())
    }

    /// The state of every source, if anything changed since the last call.
    pub fn news(&mut self) -> Option<BTreeMap<SourceId, SourceNow>> {
        // Before the copy: a change in between is news again then.
        let version = self.published.version.load(Ordering::Acquire);
        if version == self.seen {
            return None;
        }
        self.seen = version;
        // A poisoned lock is reported by `pump`.
        self.published.sources.lock().ok().map(|now| now.clone())
    }

    /// Ends the thread and waits for it. It ends after the read it is doing,
    /// of at most 1 MiB, and after stopping to watch folders, which takes at
    /// most a second for each. A read that Windows does not finish is waited
    /// for.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn send(&mut self, command: Command) {
        // In order: nothing overtakes a command that waits.
        if !self.backlog.is_empty() {
            self.backlog.push_back(command);
            return;
        }
        match self.commands.try_send(command) {
            Ok(()) => {}
            Err(TrySendError::Full(command)) => {
                self.backlog.push_back(command);
                self.signal.updated();
            }
            // The thread ended: `pump` says so.
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    fn stop(&mut self) {
        self.published.stop.cancel();
        // If the queue is full, the thread is awake anyway.
        let _ = self.commands.try_send(Command::Wake);
        if let Some(thread) = self.thread.take() {
            // A panic was reported by the panic hook already.
            let _ = thread.join();
        }
    }
}

impl Drop for LiveDriver {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The driver thread ended by a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveDriverStopped;

impl fmt::Display for LiveDriverStopped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "Logsy does not follow files any more because of an internal fault; the console has \
             the details. Start Logsy again",
        )
    }
}

impl Error for LiveDriverStopped {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_for_a_busy_thread_wait_in_their_order() {
        // A thread that takes nothing, which no real one can be made to do.
        let (commands, received) = sync_channel(COMMAND_QUEUE_CAPACITY);
        let mut driver = LiveDriver {
            commands,
            backlog: VecDeque::new(),
            published: Arc::default(),
            signal: Arc::new(UpdateSignal::new(|| {})),
            thread: None,
            seen: 0,
        };
        let count = 3 * COMMAND_QUEUE_CAPACITY as u64;
        for source in 0..count {
            driver.remove(SourceId::from_raw(source));
        }
        let mut arrived = Vec::new();
        for _ in 0..3 {
            for command in received.try_iter() {
                if let Command::Remove(source) = command {
                    arrived.push(source.get());
                }
            }
            let _ = driver.pump();
        }
        assert!(arrived.into_iter().eq(0..count));
    }
}
