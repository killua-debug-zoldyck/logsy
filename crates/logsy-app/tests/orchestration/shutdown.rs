use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use logsy_app::TaskOutcome;

use crate::support::{gate, must, orchestrator, view};

#[test]
fn shutdown_cancels_running_tasks_and_joins_every_worker() {
    let mut tasks = orchestrator::<()>(3, 8, 2);
    let exited = Arc::new(AtomicUsize::new(0));
    let (started_tx, started_rx) = gate();
    for raw in 0..3 {
        let exited = Arc::clone(&exited);
        let started_tx = started_tx.clone();
        must(
            tasks.submit(view(raw), move |context| {
                started_tx.send(()).unwrap();
                while !context.is_cancelled() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                exited.fetch_add(1, Ordering::SeqCst);
                TaskOutcome::Cancelled
            }),
            "submit",
        );
    }
    for _ in 0..3 {
        started_rx.recv().unwrap();
    }

    let started = Instant::now();
    tasks.shutdown();

    assert_eq!(
        exited.load(Ordering::SeqCst),
        3,
        "every task finished before shutdown returned"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn dropping_the_orchestrator_also_shuts_down() {
    let exited = Arc::new(AtomicUsize::new(0));
    {
        let mut tasks = orchestrator::<()>(1, 4, 1);
        let exited = Arc::clone(&exited);
        let (started_tx, started_rx) = gate();
        must(
            tasks.submit(view(1), move |context| {
                started_tx.send(()).unwrap();
                while !context.is_cancelled() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                exited.fetch_add(1, Ordering::SeqCst);
                TaskOutcome::Cancelled
            }),
            "submit",
        );
        started_rx.recv().unwrap();
    }
    assert_eq!(exited.load(Ordering::SeqCst), 1);
}

#[test]
fn shutdown_does_not_hang_when_results_were_never_read() {
    let mut tasks = orchestrator::<u32>(2, 8, 1);
    for raw in 0..6 {
        must(
            tasks.submit(view(raw), move |_| TaskOutcome::Completed(raw as u32)),
            "submit",
        );
    }
    std::thread::sleep(Duration::from_millis(50));

    let started = Instant::now();
    tasks.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}
