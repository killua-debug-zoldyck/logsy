//! Shared helpers: open files, and a driver that follows them.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{LiveDriver, Session, SessionConfig, SourceNow, UpdateSignal};
use logsy_index::CheckpointInterval;
use logsy_io::{PollConfig, RetryPolicy};
use logsy_model::SourceId;

/// A hit means that something never happens, not that the machine is slow.
pub const DEADLINE: Duration = Duration::from_secs(20);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub struct Files {
    pub folder: PathBuf,
    pub session: Option<Session>,
    pub driver: Option<LiveDriver>,
    pub now: BTreeMap<SourceId, SourceNow>,
}

impl Files {
    pub fn new(config: PollConfig) -> Self {
        Self::reading(config, SessionConfig::default())
    }

    pub fn reading(config: PollConfig, session: SessionConfig) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-live-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir_all(folder.join("logs")));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        Self {
            folder,
            session: Some(must(Session::start(session, Arc::clone(&signal)))),
            driver: Some(must(LiveDriver::start(
                config,
                RetryPolicy::default(),
                signal,
            ))),
            now: BTreeMap::new(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.join("logs").join(name)
    }

    pub fn driver(&mut self) -> &mut LiveDriver {
        match &mut self.driver {
            Some(driver) => driver,
            None => panic!("it was shut down"),
        }
    }

    /// Writes a file, opens it and follows it.
    pub fn follow(&mut self, name: &str, contents: &str) -> SourceId {
        let path = self.path(name);
        must(fs::write(&path, contents));
        let Some(session) = &mut self.session else {
            panic!("it was closed");
        };
        must(session.open(&path));
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < DEADLINE, "{name} never opens");
            session.poll();
            let opened = session.sources().iter().find(|one| one.path() == path);
            if let Some(source) = opened.filter(|one| one.file().is_some()) {
                let source = source.clone();
                self.driver().add(&source, CheckpointInterval::default());
                return source.id();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Takes over what the driver says now.
    pub fn look(&mut self) {
        must(self.driver().pump());
        if let Some(now) = self.driver().news() {
            self.now = now;
        }
    }

    /// Looks at what the driver says until `done`.
    pub fn wait(&mut self, what: &str, done: impl Fn(&BTreeMap<SourceId, SourceNow>) -> bool) {
        let started = Instant::now();
        loop {
            self.look();
            if done(&self.now) {
                return;
            }
            assert!(started.elapsed() < DEADLINE, "never happened: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn wait_for_lines(&mut self, source: SourceId, lines: u64) {
        self.wait(&format!("{lines} lines"), |now| {
            now.get(&source).is_some_and(|now| now.line_count == lines)
        });
    }

    pub fn now(&self, source: SourceId) -> &SourceNow {
        match self.now.get(&source) {
            Some(now) => now,
            None => panic!("nothing is known of it"),
        }
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        // The files are closed before their folder is removed.
        self.driver = None;
        self.session = None;
        self.now.clear();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub fn append(path: &Path, text: &str) {
    let mut file = must(OpenOptions::new().append(true).open(path));
    must(file.write_all(text.as_bytes()));
}

pub fn fast() -> PollConfig {
    let (min, max) = (Duration::from_millis(10), Duration::from_millis(20));
    must(PollConfig::new(min, max, 64))
}
