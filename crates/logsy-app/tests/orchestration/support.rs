//! Shared helpers: polling with a deadline and simple gates.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use logsy_app::{Orchestrator, OrchestratorConfig, TaskOutcome, TaskUpdate, UpdateKind, ViewId};

/// Long enough that a correct implementation never hits it on a loaded CI
/// runner; a hit means the behaviour is wrong, not slow.
pub const DEADLINE: Duration = Duration::from_secs(10);

pub fn must<T, E: std::fmt::Debug>(result: Result<T, E>, step: &str) -> T {
    result.unwrap_or_else(|error| panic!("{step}: {error:?}"))
}

pub fn orchestrator<T: Send + 'static>(
    workers: usize,
    task_queue: usize,
    update_queue: usize,
) -> Orchestrator<T> {
    let config = must(
        OrchestratorConfig::new(workers, task_queue, update_queue),
        "config",
    );
    must(Orchestrator::start(config), "start")
}

pub fn view(raw: u64) -> ViewId {
    ViewId::from_raw(raw)
}

/// Polls until an update satisfies `wanted`, collecting everything seen.
pub fn poll_until<T: Send + 'static>(
    orchestrator: &mut Orchestrator<T>,
    mut wanted: impl FnMut(&TaskUpdate<T>) -> bool,
) -> Vec<TaskUpdate<T>> {
    let started = Instant::now();
    let mut seen = Vec::new();
    loop {
        while let Some(update) = orchestrator.try_next_update() {
            let done = wanted(&update);
            seen.push(update);
            if done {
                return seen;
            }
        }
        assert!(
            started.elapsed() < DEADLINE,
            "no matching update before the deadline"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Polls until the task with `view` finishes, returning every update seen.
pub fn poll_until_finished<T: Send + 'static>(
    orchestrator: &mut Orchestrator<T>,
    view: ViewId,
) -> Vec<TaskUpdate<T>> {
    poll_until(orchestrator, |update| {
        update.view == view && matches!(update.kind, UpdateKind::Finished(_))
    })
}

/// The finished outcome among `updates`, if any.
pub fn outcome<T>(updates: Vec<TaskUpdate<T>>) -> TaskOutcome<T> {
    updates
        .into_iter()
        .rev()
        .find_map(|update| match update.kind {
            UpdateKind::Finished(outcome) => Some(outcome),
            UpdateKind::Progress(_) | UpdateKind::Partial(_) => None,
        })
        .unwrap_or_else(|| panic!("no finished update"))
}

/// A one-shot signal from a test to a task, or back.
pub fn gate() -> (Sender<()>, Receiver<()>) {
    channel()
}

/// Polls for a short while and returns everything delivered, for checking
/// that something is *not* delivered.
pub fn drain_for<T: Send + 'static>(
    orchestrator: &mut Orchestrator<T>,
    duration: Duration,
) -> Vec<TaskUpdate<T>> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while started.elapsed() < duration {
        while let Some(update) = orchestrator.try_next_update() {
            seen.push(update);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    seen
}
