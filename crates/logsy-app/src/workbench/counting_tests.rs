//! What needs a source that fails while it is read or workers that are
//! busy, which the public interface cannot bring about.

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use logsy_analytics::AggregationLimits;
use logsy_model::{CancellationToken, SourceId};
use logsy_parser::{BuiltinProfile, ProfileLimits, TimeRange, UtcTimestamp};

use crate::frequency::{CountRequest, count};
use crate::{
    FrequencyChoice, FrequencyStage, ReadingChoice, TaskOutcome, UpdateSignal, ViewId, Workbench,
    WorkbenchConfig,
};

/// A hit means that something never happens, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(60);

fn must<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

fn some<T>(value: Option<T>) -> T {
    value.unwrap_or_else(|| panic!("there is none"))
}

fn run(workbench: &mut Workbench, what: &str, done: impl Fn(&Workbench) -> bool) {
    let started = Instant::now();
    loop {
        workbench.poll();
        if done(workbench) {
            return;
        }
        assert!(started.elapsed() < DEADLINE, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn frames_for_a_while(workbench: &mut Workbench) {
    for _ in 0..100 {
        workbench.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A line `second` seconds after 09:15:00, within the hour.
fn line(second: u32) -> String {
    format!(
        "2026-03-01 09:{:02}:{:02}.000 INFO x\n",
        15 + second / 60 % 45,
        second % 60
    )
}

fn generic_in_utc() -> ReadingChoice {
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    choice
}

/// A workbench with two logs: `broken.log` of 3,000 events, `good.log` of
/// one, both read with the generic profile in UTC.
struct Logs {
    folder: PathBuf,
    workbench: Workbench,
    broken: SourceId,
    good: SourceId,
}

impl Logs {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-app-counting-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir_all(&folder));
        let broken = folder.join("broken.log");
        must(fs::write(&broken, (0..3_000).map(line).collect::<String>()));
        let good = folder.join("good.log");
        must(fs::write(&good, line(30)));
        let signal = Arc::new(UpdateSignal::new(|| {}));
        let mut workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
        must(workbench.session_mut().open(&broken));
        must(workbench.session_mut().open(&good));
        run(&mut workbench, "the files", |workbench| {
            workbench
                .session()
                .sources()
                .iter()
                .all(|source| source.file().is_some())
        });
        let ids: Vec<_> = workbench
            .session()
            .sources()
            .iter()
            .map(|one| one.id())
            .collect();
        for id in &ids {
            must(workbench.set_reading(*id, generic_in_utc()));
        }
        Self {
            folder,
            workbench,
            broken: ids[0],
            good: ids[1],
        }
    }

    fn request(&self, range: Option<TimeRange>) -> CountRequest {
        CountRequest {
            sources: self.workbench.sources_to_read(),
            chosen: None,
            query: None,
            range,
            search: self.workbench.config.timeline.search,
            profiles: ProfileLimits::default(),
            regex: self.workbench.config.search.regex,
            buckets: AggregationLimits::default(),
            top_field: None,
        }
    }

    /// Counts, cutting `broken.log` short once the task first tells progress
    /// after `after` bytes.
    fn count_cut(&self, range: Option<TimeRange>, after: u64) -> crate::frequency::CountAnswer {
        let cut = Cell::new(false);
        let path = self.folder.join("broken.log");
        let answer = count(self.request(range), &CancellationToken::new(), |progress| {
            if progress.completed > after && !cut.replace(true) {
                must(fs::write(&path, line(0)));
            }
        });
        assert!(cut.get(), "never cut");
        answer
    }

    fn end(self) {
        self.workbench.shutdown();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn forty_minutes() -> TimeRange {
    let at = |seconds: i64| some(UtcTimestamp::from_unix(1_772_356_500 + seconds, 0));
    must(TimeRange::new(at(0), at(2_400)))
}

#[test]
fn a_source_that_fails_while_counted_is_listed_and_adds_nothing() {
    let logs = Logs::new();
    let counted = some(must(logs.count_cut(Some(forty_minutes()), 0)));
    let [failed] = counted.failed.as_slice() else {
        panic!("{:?}", counted.failed);
    };
    assert_eq!(failed.source, logs.broken);
    assert_eq!(failed.label, "broken.log");
    assert!(!failed.reason.is_empty());
    // Counted again without it: only the good source's one event.
    let frequency = some(counted.frequency.as_ref());
    let total: u64 = frequency
        .buckets()
        .iter()
        .map(|bucket| bucket.total())
        .sum();
    assert_eq!(total, 1);
    let read: Vec<_> = counted.read.iter().map(|one| one.source).collect();
    assert_eq!(read, [logs.good]);
    logs.end();
}

#[test]
fn a_source_that_fails_while_its_times_are_found_is_not_counted() {
    let logs = Logs::new();
    // Without a range, the first pass finds the times.
    let counted = some(must(logs.count_cut(None, 0)));
    assert_eq!(counted.failed.len(), 1);
    let frequency = some(counted.frequency.as_ref());
    let total: u64 = frequency
        .buckets()
        .iter()
        .map(|bucket| bucket.total())
        .sum();
    assert_eq!(total, 1);
    assert_eq!(frequency.buckets().len(), 1);
    logs.end();
}

/// Keeps the counting worker busy until the sender is dropped.
fn hold_worker(workbench: &mut Workbench) -> Sender<()> {
    let tasks = &mut workbench.counting.tasks;
    let view = ViewId::from_raw(7);
    let (release, released) = channel::<()>();
    let (started, has_started) = channel::<()>();
    must(tasks.submit(view, move |_| {
        let _ = started.send(());
        let _ = released.recv_timeout(DEADLINE);
        TaskOutcome::Cancelled
    }));
    must(has_started.recv_timeout(DEADLINE));
    tasks.close_view(view);
    release
}

fn stage(workbench: &Workbench) -> Option<FrequencyStage> {
    workbench.frequency().map(|one| one.stage().clone())
}

#[test]
fn a_refused_count_is_not_overwritten_by_the_old_answer() {
    let mut logs = Logs::new();
    let workbench = &mut logs.workbench;
    workbench.show_frequency();
    run(workbench, "the count", |workbench| {
        stage(workbench) == Some(FrequencyStage::Counted)
    });
    let held = hold_worker(workbench);
    // The queue holds four: the drop of the old counts and three counts.
    for _ in 0..3 {
        workbench.count_now();
        assert_eq!(stage(workbench), Some(FrequencyStage::Counting));
    }
    workbench.set_frequency_choice(FrequencyChoice::default());
    let refused = stage(workbench);
    assert!(
        matches!(refused, Some(FrequencyStage::Failed(_))),
        "{refused:?}"
    );
    drop(held);
    frames_for_a_while(workbench);
    assert_eq!(stage(workbench), refused);
    assert!(
        workbench
            .frequency()
            .is_some_and(|one| one.frequency().is_none())
    );
    logs.end();
}
