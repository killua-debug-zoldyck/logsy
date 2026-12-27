//! The signal and the pacer together, as a UI thread and workers use them.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use logsy_app::{FrameAction, FramePacer, RefreshRate, UpdateSignal};

use crate::support::must;

const WORKERS: u64 = 4;
const UPDATES: u64 = 50_000;
/// No progress for this long means the last update was lost.
const STALL: Duration = Duration::from_secs(10);

#[test]
fn many_updates_wake_the_view_once_per_frame_and_the_last_is_drawn() {
    let (waker, woken) = channel();
    let signal = Arc::new(UpdateSignal::new(move || {
        // The view is gone only when the test is over.
        let _ = waker.send(());
    }));
    let applied = Arc::new(AtomicU64::new(0));
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (signal, applied) = (Arc::clone(&signal), Arc::clone(&applied));
            thread::spawn(move || {
                for _ in 0..UPDATES {
                    applied.fetch_add(1, Ordering::Relaxed);
                    signal.updated();
                }
            })
        })
        .collect();

    // 200 Hz: a frame every 5 ms.
    let rate = must(RefreshRate::from_millihertz(200_000));
    let mut pacer = FramePacer::new(rate);
    let started = Instant::now();
    let (mut wakes, mut frames, mut shown) = (0_u64, 0_u64, 0);
    let mut progress = Instant::now();
    while shown < WORKERS * UPDATES {
        assert!(progress.elapsed() < STALL, "stuck at {shown} updates");
        if signal.is_pending() {
            pacer.request_frame();
        }
        let wait = match pacer.next_action(Instant::now()) {
            FrameAction::Draw => {
                signal.take();
                shown = applied.load(Ordering::Relaxed);
                frames += 1;
                progress = Instant::now();
                continue;
            }
            FrameAction::WaitUntil(at) => at.saturating_duration_since(Instant::now()),
            FrameAction::Idle => STALL,
        };
        match woken.recv_timeout(wait) {
            Ok(()) => wakes += 1,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => panic!("the signal is alive"),
        }
    }
    let periods = started.elapsed().as_nanos() / rate.period().as_nanos() + 1;
    for worker in workers {
        must(worker.join().map_err(|_| "a worker panicked"));
    }
    wakes += woken.try_iter().count() as u64;

    assert!(u128::from(frames) <= periods + 1, "{frames} in {periods}");
    assert!(wakes <= frames + 1, "{wakes} wakes for {frames} frames");
    // After the last frame everything is quiet, unless an update came later.
    while signal.take() {}
    assert!(woken.recv_timeout(Duration::from_millis(20)).is_err());
}
