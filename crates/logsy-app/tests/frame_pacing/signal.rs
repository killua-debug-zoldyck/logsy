use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_app::UpdateSignal;

fn counted() -> (UpdateSignal, Arc<AtomicU32>) {
    let wakes = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&wakes);
    let signal = UpdateSignal::new(move || {
        counter.fetch_add(1, Ordering::Relaxed);
    });
    (signal, wakes)
}

#[test]
fn there_is_no_wake_without_an_update() {
    let (signal, wakes) = counted();
    assert!(!signal.is_pending());
    assert!(!signal.take());
    assert_eq!(wakes.load(Ordering::Relaxed), 0);
}

#[test]
fn updates_before_the_next_frame_wake_the_view_once() {
    let (signal, wakes) = counted();
    for _ in 0..1_000 {
        signal.updated();
    }
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert!(signal.is_pending());
    assert!(signal.take());
    assert!(!signal.is_pending());
    assert!(!signal.take());
}

#[test]
fn an_update_after_a_frame_took_the_last_one_wakes_again() {
    let (signal, wakes) = counted();
    signal.updated();
    assert!(signal.take());
    signal.updated();
    assert_eq!(wakes.load(Ordering::Relaxed), 2);
    assert!(signal.take());
}
