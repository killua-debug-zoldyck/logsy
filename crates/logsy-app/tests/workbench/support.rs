//! Shared helpers: a workbench that shows one log, and is polled as a window
//! does it.

use std::fmt::Display;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use logsy_app::{
    ActiveSearch, SearchInput, SearchLimits, SearchStage, SearchTotals, Step, TabId, UpdateSignal,
    Workbench, WorkbenchConfig,
};
use logsy_search::SearchConfig;

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);
/// Rows in the window.
pub const ROWS: usize = 20;

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

/// A workbench with a folder for its logs, removed when dropped.
pub struct Bench {
    pub folder: PathBuf,
    /// `None` only while it is dropped.
    workbench: Option<Workbench>,
}

impl Bench {
    pub fn with(limits: SearchLimits) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-searching-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let config = WorkbenchConfig {
            search: limits,
            ..WorkbenchConfig::default()
        };
        let signal = Arc::new(UpdateSignal::new(|| {}));
        Self {
            folder,
            workbench: Some(must(Workbench::start(config, signal))),
        }
    }

    /// A workbench that shows the start of a log with `contents`.
    pub fn showing(contents: impl AsRef<[u8]>) -> Self {
        Self::showing_with(SearchLimits::default(), contents)
    }

    pub fn showing_with(limits: SearchLimits, contents: impl AsRef<[u8]>) -> Self {
        let mut bench = Self::with(limits);
        bench.open("app.log", contents);
        let mut view = some(bench.bench().view());
        view.rows.to_start();
        view.moved(false);
        bench.settle();
        bench
    }

    /// Writes a log and shows it. It follows the newest line.
    pub fn open(&mut self, name: &str, contents: impl AsRef<[u8]>) -> TabId {
        let path = self.folder.join(name);
        must(fs::write(&path, contents));
        let tab = must(self.bench().session_mut().open(&path));
        self.wait("the file", |bench| {
            bench.view().is_some_and(|view| {
                view.tab == tab && view.now.indexed_bytes == view.now.source_len
            })
        });
        self.settle();
        tab
    }

    pub fn bench(&mut self) -> &mut Workbench {
        some(self.workbench.as_mut())
    }

    pub fn append(&self, name: &str, text: &str) {
        let path = self.folder.join(name);
        let mut file = must(fs::OpenOptions::new().append(true).open(path));
        must(file.write_all(text.as_bytes()));
    }

    /// What a window does for one frame.
    pub fn frame(&mut self) {
        let bench = self.bench();
        bench.poll();
        if let Some(view) = bench.view() {
            view.rows.resize(ROWS);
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

    /// Waits for the rows in view.
    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.wait("rows", |bench| {
                bench.view().is_none_or(|view| !view.rows.is_waiting())
            });
        }
    }

    /// Starts a search and does not wait for it.
    pub fn start(&mut self, input: SearchInput) {
        self.bench().search(input);
    }

    /// Searches for `text` and waits for the end, and for the rows there.
    pub fn search(&mut self, text: &str) {
        self.start(word(text));
        self.wait_for_end();
    }

    pub fn wait_for_end(&mut self) {
        self.wait("the end of the search", |bench| {
            active(bench).stage() != &SearchStage::Running
        });
        self.settle();
    }

    pub fn active(&mut self) -> &ActiveSearch {
        active(self.bench())
    }

    pub fn totals(&mut self) -> SearchTotals {
        self.active().totals()
    }

    /// The selected bytes of the file.
    pub fn selected(&mut self) -> Option<(u64, u64)> {
        let selection = self.bench().view()?.selection()?;
        Some((selection.start().get(), selection.end().get()))
    }

    /// The number of the first line in view.
    pub fn top_line(&mut self) -> Option<u64> {
        self.settle();
        self.bench().view()?.rows.top().line
    }

    /// Steps, and returns the line of the match that is current then.
    pub fn step(&mut self, way: Step) -> Option<u64> {
        self.bench().step_match(way);
        self.settle();
        self.current_line()
    }

    pub fn current_line(&mut self) -> Option<u64> {
        self.active().current().map(|found| found.line_number)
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

pub fn active(bench: &Workbench) -> &ActiveSearch {
    some(bench.active_search())
}

/// A search for exactly `text`.
pub fn word(text: &str) -> SearchInput {
    SearchInput {
        text: text.to_owned(),
        ..SearchInput::default()
    }
}

pub fn regex(text: &str) -> SearchInput {
    SearchInput {
        is_regex: true,
        ..word(text)
    }
}

/// Limits that make a search slow, so that a test can act while it runs.
pub fn slowly() -> SearchLimits {
    SearchLimits {
        reading: must(SearchConfig::new(1, 1024 * 1024)),
        ..SearchLimits::default()
    }
}

/// `count` lines; those whose number `is_hit` end with a hit.
pub fn lines(count: usize, is_hit: impl Fn(usize) -> bool) -> String {
    (1..=count)
        .map(|line| format!("line {line}{}\n", if is_hit(line) { " hit" } else { "" }))
        .collect()
}

/// Moves the file at `path` aside and puts a new one with `contents` in its
/// place. That one is whole when it appears, since Logsy can look at any
/// moment.
pub fn rotate(path: &std::path::Path, contents: impl AsRef<[u8]>) {
    let new = path.with_extension("new");
    must(fs::write(&new, contents));
    must(fs::rename(path, path.with_extension("log.1")));
    must(fs::rename(&new, path));
}
