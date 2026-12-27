//! Shared helpers: a folder of logs, and a session that is polled until it
//! has nothing left to do.

use std::fmt::Display;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{
    LinePosition, Session, SessionConfig, SourceStage, SourceState, TabContent, TabId, TabPlace,
    UpdateSignal,
};
use logsy_model::{ByteOffset, FileGeneration, SourceId};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(10);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

/// A temporary folder, removed when dropped.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "logsy-app-session-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&path));
        Self(path)
    }

    pub fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        must(fs::write(&path, contents));
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn session() -> Session {
    session_with(SessionConfig::default())
}

pub fn session_with(config: SessionConfig) -> Session {
    must(Session::start(config, Arc::new(UpdateSignal::new(|| {}))))
}

/// Polls until no source is being opened and every closed one has its
/// evidence.
pub fn settle(session: &mut Session) {
    let is_settled = |session: &Session| {
        let opening = session
            .sources()
            .iter()
            .any(|source| matches!(source.stage(), SourceStage::Opening));
        let without_evidence = session
            .history()
            .iter()
            .any(|entry| entry.state == SourceState::Closed { evidence: None });
        !opening && !without_evidence
    };
    let started = Instant::now();
    while !is_settled(session) {
        assert!(started.elapsed() < DEADLINE, "the session never settles");
        session.poll();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Opens each path and waits for all of them.
pub fn open(session: &mut Session, paths: &[&PathBuf]) -> Vec<TabId> {
    let tabs = paths.iter().map(|path| must(session.open(path))).collect();
    settle(session);
    tabs
}

pub fn source_of(session: &Session, tab: TabId) -> SourceId {
    some(session.tab(tab).and_then(|tab| tab.source()))
}

/// Why the source of `tab` is not open.
pub fn failure(session: &Session, tab: TabId) -> String {
    match some(session.source(source_of(session, tab))).stage() {
        SourceStage::Failed { reason } => reason.clone(),
        other => panic!("{other:?}"),
    }
}

/// The names of the tabs, with a star at the active one.
pub fn names(session: &Session) -> Vec<String> {
    session
        .tabs()
        .iter()
        .map(|tab| {
            let is_active = session.active() == Some(tab.id());
            let label = tab
                .source()
                .and_then(|source| session.source(source))
                .map_or("timeline", |source| source.label());
            format!("{}{label}", if is_active { "*" } else { "" })
        })
        .collect()
}

pub fn line(session: &Session, tab: TabId, line: u64, offset: u64) -> LinePosition {
    let source = source_of(session, tab);
    LinePosition {
        source,
        generation: some(some(session.source(source)).file()).generation,
        line,
        offset: ByteOffset::new(offset),
    }
}

/// Pauses `tab` at a line.
pub fn pause(session: &mut Session, tab: TabId, number: u64, offset: u64) {
    let at = line(session, tab, number, offset);
    match some(session.source_tab_mut(tab)).place_mut() {
        TabPlace::Ready { follow, .. } => must(follow.pause_at(Some(at))),
        TabPlace::Pending(_) => panic!("the source is not open"),
    }
}

/// The line at which `tab` is paused, and whether it is stale.
pub fn paused_at(session: &Session, tab: TabId) -> Option<(u64, bool)> {
    let TabContent::Source(tab) = some(session.tab(tab)).content() else {
        panic!("not a tab of raw lines");
    };
    match tab.place() {
        TabPlace::Ready { follow, .. } => follow
            .anchor()
            .map(|anchor| (anchor.position.line, anchor.stale.is_some())),
        TabPlace::Pending(_) => panic!("the source is not open"),
    }
}

pub fn generation(raw: u32) -> FileGeneration {
    FileGeneration::from_raw(raw)
}
