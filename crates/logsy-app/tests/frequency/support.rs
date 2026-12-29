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
    ActiveFrequency, FrequencyChoice, FrequencyStage, ReadingChoice, SourceStage, UpdateSignal,
    Workbench, WorkbenchConfig,
};
use logsy_model::SourceId;
use logsy_parser::{BuiltinProfile, TimeRange, UtcTimestamp};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

/// 2026-03-01 09:15:00 UTC plus `seconds`.
pub fn at(seconds: i64) -> UtcTimestamp {
    some(UtcTimestamp::from_unix(1_772_356_500 + seconds, 0))
}

/// From `from` to `to` seconds after 09:15:00.
pub fn range(from: i64, to: i64) -> TimeRange {
    must(TimeRange::new(at(from), at(to)))
}

/// The 40 minutes from 09:15:00, which Logsy counts in 240 buckets of 10 s.
pub fn forty_minutes() -> TimeRange {
    range(0, 2_400)
}

/// A line of the generic text format, `seconds` after 09:15:00.
pub fn text_line(seconds: u32, level: &str, message: &str) -> String {
    let at = 9 * 3_600 + 15 * 60 + seconds;
    format!(
        "2026-03-01 {:02}:{:02}:{:02}.000 {level} {message}\n",
        at / 3_600,
        at / 60 % 60,
        at % 60
    )
}

/// The same as a JSON line, in UTC.
pub fn json_line(seconds: u32, level: &str, message: &str) -> String {
    let at = 9 * 3_600 + 15 * 60 + seconds;
    format!(
        "{{\"timestamp\":\"2026-03-01T{:02}:{:02}:{:02}.000Z\",\"level\":\"{level}\",\
         \"message\":\"{message}\"}}\n",
        at / 3_600,
        at / 60 % 60,
        at % 60
    )
}

/// The choice of the generic text profile with its times in UTC.
pub fn text_in_utc() -> ReadingChoice {
    let mut choice = text_without_zone();
    choice.time_zone = Some("UTC".to_owned());
    choice
}

/// The generic text profile with no time zone: its times cannot be placed.
pub fn text_without_zone() -> ReadingChoice {
    let mut choice = ReadingChoice::default();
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
    /// A bench whose counts take the finer buckets these tests were written
    /// for: up to 240, as the Metrics chart does. The window's own limit is
    /// tested in `tests/ui`.
    pub fn new() -> Self {
        Self::with(WorkbenchConfig {
            events_buckets: logsy_app::EventsBuckets(240),
            ..WorkbenchConfig::default()
        })
    }

    pub fn with(config: WorkbenchConfig) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-frequency-{}-{}",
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

    /// Appends, so that the file grows without being emptied first.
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

    /// Shows the Events chart and waits for its first count.
    pub fn count(&mut self) {
        self.bench().show_frequency();
        self.wait_for_end();
    }

    /// Shows the Events chart, counts with `choice` and waits for it.
    pub fn count_with(&mut self, choice: FrequencyChoice) {
        self.bench().show_frequency();
        self.bench().set_frequency_choice(choice);
        self.wait_for_end();
    }

    pub fn wait_for_end(&mut self) {
        self.wait("the count", |bench| {
            bench.frequency().is_some_and(|frequency| {
                !matches!(
                    frequency.stage(),
                    FrequencyStage::Waiting | FrequencyStage::Counting
                )
            })
        });
    }

    pub fn active(&mut self) -> &ActiveFrequency {
        some(self.bench().frequency())
    }

    /// The stage, which must be counted.
    pub fn counted(&mut self) -> &ActiveFrequency {
        let active = self.active();
        assert_eq!(active.stage(), &FrequencyStage::Counted);
        active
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

/// A count of the 40 minutes from 09:15:00, for `query` if one is given.
pub fn forty_minutes_for(query: Option<&str>) -> FrequencyChoice {
    FrequencyChoice {
        sources: None,
        query: query.map(|text| logsy_app::SearchInput {
            text: text.to_owned(),
            ..logsy_app::SearchInput::default()
        }),
        range: Some(forty_minutes()),
        top_field: None,
    }
}

/// The rows of an RFC 4180 file as Logsy writes it: CRLF after every row,
/// quotes around a field with a comma, quote or line break.
pub fn csv_rows(path: &std::path::Path) -> Vec<Vec<String>> {
    let text = must(fs::read_to_string(path));
    let mut rows = Vec::new();
    let (mut row, mut field, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(char) = chars.next() {
        match (quoted, char) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (_, '"') => quoted = !quoted,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') if chars.peek() == Some(&'\n') => {
                chars.next();
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (_, other) => field.push(other),
        }
    }
    assert!(field.is_empty() && row.is_empty(), "a row without its CRLF");
    rows
}

/// The `key,value` rows of an export's `about.csv` in `folder`.
pub fn about(folder: &std::path::Path) -> std::collections::BTreeMap<String, String> {
    let rows = csv_rows(&folder.join("about.csv"));
    rows.into_iter()
        .skip(1)
        .map(|row| (row[0].clone(), row[1].clone()))
        .collect()
}

/// Waits until the chart export has ended, and returns how.
pub fn wait_for_export(bench: &mut Bench) -> logsy_app::ChartExportStage {
    bench.wait("the export", |bench| {
        bench
            .chart_export()
            .is_some_and(|export| export.stage() != &logsy_app::ChartExportStage::Exporting)
    });
    some(bench.bench().chart_export()).stage().clone()
}
