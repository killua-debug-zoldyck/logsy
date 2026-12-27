//! What needs the workers of the chart's records to be busy, which the
//! public interface cannot bring about.

use std::fs;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use logsy_parser::{BuiltinProfile, TimeRange, UtcTimestamp};

use crate::{
    FrequencyChoice, FrequencyStage, ReadingChoice, RecordsStage, TaskOutcome, UpdateSignal,
    ViewId, Workbench, WorkbenchConfig,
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

/// Keeps a worker of the records busy until the sender is dropped.
fn hold_worker(workbench: &mut Workbench, view: u64) -> Sender<()> {
    let tasks = &mut workbench.listing.tasks;
    let view = ViewId::from_raw(view);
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

fn stage(workbench: &Workbench) -> Option<RecordsStage> {
    workbench.chart_records().map(|one| one.stage().clone())
}

#[test]
fn a_refused_list_is_not_overwritten_by_an_old_answer() {
    let path = std::env::temp_dir().join(format!("logsy-app-listing-{}.log", std::process::id()));
    must(fs::write(&path, "2026-03-01 09:15:01.000 INFO x\n"));
    let signal = Arc::new(UpdateSignal::new(|| {}));
    let mut workbench = must(Workbench::start(WorkbenchConfig::default(), signal));
    must(workbench.session_mut().open(&path));
    run(&mut workbench, "the file", |workbench| {
        workbench.session().sources()[0].file().is_some()
    });
    let source = workbench.session().sources()[0].id();
    let mut choice = ReadingChoice {
        time_zone: Some("UTC".to_owned()),
        ..ReadingChoice::default()
    };
    choice.set_builtin(Some(BuiltinProfile::GenericText));
    must(workbench.set_reading(source, choice));
    workbench.show_frequency();
    let start = some(UtcTimestamp::from_unix(1_772_356_500, 0));
    let end = some(UtcTimestamp::from_unix(1_772_356_500 + 2_400, 0));
    workbench.set_frequency_choice(FrequencyChoice {
        range: Some(must(TimeRange::new(start, end))),
        ..FrequencyChoice::default()
    });
    run(&mut workbench, "the count", |workbench| {
        workbench
            .frequency()
            .is_some_and(|one| one.stage() == &FrequencyStage::Counted)
    });

    let held = [
        hold_worker(&mut workbench, 7),
        hold_worker(&mut workbench, 8),
    ];
    // The queue holds four.
    for _ in 0..4 {
        workbench.list_event_records(0..1);
        assert_eq!(stage(&workbench), Some(RecordsStage::Finding));
    }
    workbench.list_event_records(0..1);
    let refused = stage(&workbench);
    assert!(
        matches!(refused, Some(RecordsStage::Failed(_))),
        "{refused:?}"
    );
    drop(held);
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(300) {
        workbench.poll();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(stage(&workbench), refused);
    assert!(some(workbench.chart_records()).records().is_empty());
    workbench.shutdown();
    let _ = fs::remove_file(&path);
}
