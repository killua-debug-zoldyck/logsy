//! Shared helpers: a folder of logs in two formats, and a workbench that is
//! polled as a window does it.

use std::fmt::Display;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{
    ActiveTimeline, ReadingChoice, SourceStage, TabId, TimelineStage, UpdateSignal, Workbench,
    WorkbenchConfig,
};
use logsy_model::SourceId;
use logsy_parser::{BuiltinProfile, Placement, Timeline};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

/// A line of the generic text format, `seconds` after 09:15:00.
pub fn text_line(seconds: u32, level: &str, message: &str) -> String {
    format!(
        "2026-03-01 09:{:02}:{:02}.000 {level} {message}\n",
        15 + seconds / 60,
        seconds % 60
    )
}

/// The same as a JSON line, in UTC.
pub fn json_line(seconds: u32, level: &str, message: &str) -> String {
    format!(
        "{{\"timestamp\":\"2026-03-01T09:{:02}:{:02}.000Z\",\"level\":\"{level}\",\
         \"message\":\"{message}\"}}\n",
        15 + seconds / 60,
        seconds % 60
    )
}

/// The choice of the generic text profile with its times in UTC.
pub fn text_in_utc() -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

pub fn json() -> ReadingChoice {
    let mut choice = ReadingChoice::default();
    choice.set_builtin(Some(BuiltinProfile::JsonLines));
    choice
}

/// A workbench with a folder for its logs, removed when dropped.
pub struct Bench {
    pub folder: PathBuf,
    /// `None` only while it is dropped.
    workbench: Option<Workbench>,
}

impl Bench {
    pub fn new() -> Self {
        Self::with(WorkbenchConfig::default())
    }

    pub fn with(config: WorkbenchConfig) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-timeline-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        Self {
            folder,
            workbench: Some(must(Workbench::start(config, signal))),
        }
    }

    pub fn bench(&mut self) -> &mut Workbench {
        some(self.workbench.as_mut())
    }

    pub fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.folder.join(name);
        must(fs::write(&path, contents));
        path
    }

    pub fn append(&self, name: &str, text: &str) {
        let path = self.folder.join(name);
        let mut file = must(fs::OpenOptions::new().append(true).open(path));
        must(file.write_all(text.as_bytes()));
    }

    /// Writes a log, opens it, waits for it and chooses `reading` for it.
    pub fn log(&mut self, name: &str, contents: &str, reading: ReadingChoice) -> SourceId {
        let path = self.write(name, contents);
        let tab = must(self.bench().session_mut().open(&path));
        self.settle();
        let source = some(self.bench().session().tab(tab).and_then(|tab| tab.source()));
        must(self.bench().set_reading(source, reading));
        source
    }

    /// What a window does for one frame.
    pub fn frame(&mut self) {
        let bench = self.bench();
        bench.poll();
        // As many rows as a window shows.
        if let Some(view) = bench.view() {
            view.rows.resize(20);
        }
        bench.read_ahead();
    }

    pub fn wait(&mut self, what: &str, done: impl Fn(&mut Workbench) -> bool) {
        let started = Instant::now();
        loop {
            self.frame();
            if done(self.bench()) {
                return;
            }
            assert!(started.elapsed() < DEADLINE, "never: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Frames for a while, so that an answer that should not count would be
    /// taken over.
    pub fn frames_for_a_while(&mut self) {
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(200) {
            self.frame();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits until every source is open or failed and followed.
    pub fn settle(&mut self) {
        self.wait("the files", |bench| {
            bench
                .session()
                .sources()
                .iter()
                .all(|source| !matches!(source.stage(), SourceStage::Opening))
        });
        // The view is there only once the file is followed. A file that is
        // changed before that is followed from its new content, so that
        // the change is never seen.
        self.wait("the active file", |bench| {
            let tabs = bench.session();
            let source = tabs.active().and_then(|tab| tabs.tab(tab)?.source());
            let is_open = source
                .and_then(|source| tabs.source(source)?.file())
                .is_some();
            !is_open
                || bench.view().is_some_and(|view| {
                    let len = view
                        .source
                        .file()
                        .map(|file| must(file.reader.current_len()));
                    Some(view.now.indexed_bytes) == len
                })
        });
    }

    /// Opens the timeline and waits for it.
    pub fn build(&mut self) -> TabId {
        let tab = must(self.bench().open_timeline());
        self.wait_for_end();
        tab
    }

    pub fn wait_for_end(&mut self) {
        self.wait("the timeline", |bench| {
            bench.timeline().is_some_and(|timeline| {
                !matches!(
                    timeline.stage(),
                    TimelineStage::Waiting | TimelineStage::Building
                )
            })
        });
    }

    pub fn active(&mut self) -> &ActiveTimeline {
        some(self.bench().timeline())
    }

    pub fn timeline(&mut self) -> &Timeline {
        let active = self.active();
        let stage = active.stage().clone();
        active
            .timeline()
            .unwrap_or_else(|| panic!("not built: {stage:?}"))
    }

    /// (label, first line) of every entry, in the order of the timeline.
    pub fn rows(&mut self) -> Vec<(String, u64)> {
        let timeline = self.timeline();
        timeline
            .window(0..timeline.len())
            .iter()
            .map(|entry| {
                let line = entry.event().lines().first();
                (timeline.label(entry).to_owned(), line)
            })
            .collect()
    }

    pub fn placements(&mut self) -> Vec<Placement> {
        let timeline = self.timeline();
        let entries = timeline.window(0..timeline.len());
        entries.iter().map(|entry| entry.placement()).collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        if let Some(workbench) = self.workbench.take() {
            workbench.shutdown();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub fn row(label: &str, line: u64) -> (String, u64) {
    (label.to_owned(), line)
}
