//! Frames are drawn on demand: a change asks egui for exactly one, and none is
//! lost. egui's repaint request stands in for the window.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Context, RawInput, ViewportId, ViewportInfo};
use logsy_app::ui::FrameLoop;
use logsy_app::{Orchestrator, OrchestratorConfig, Progress, TaskOutcome, UpdateKind, ViewId};

use crate::support::{frame, input, must};

/// A hit means that a wake was lost, not that the machine is slow.
const DEADLINE: Duration = Duration::from_secs(10);
/// Long enough for a wrong wake to arrive.
const QUIET: Duration = Duration::from_millis(50);

/// What eframe's event loop does: sleep until egui asks for a frame.
struct EventLoop {
    ctx: Context,
    requests: Receiver<()>,
    frames: FrameLoop,
    drawn: u64,
}

impl EventLoop {
    fn new() -> Self {
        let ctx = Context::default();
        let (sender, requests) = channel();
        ctx.set_request_repaint_callback(move |_| {
            // The loop is gone only when the test is over.
            let _ = sender.send(());
        });
        let frames = FrameLoop::new(&ctx);
        let mut event_loop = Self {
            ctx,
            requests,
            frames,
            drawn: 0,
        };
        event_loop.settle();
        event_loop
    }

    fn draw(&mut self) {
        let mut input = input(Vec::new());
        with_refresh_rate(&mut input, 200.0);
        let (ctx, frames) = (&self.ctx, &mut self.frames);
        frame(ctx, input, |ui| frames.begin_frame(ui.ctx()));
        self.drawn += 1;
    }

    /// Draws egui's own first frames.
    fn settle(&mut self) {
        self.draw();
        while self.wait(QUIET) {
            self.draw();
        }
        self.drawn = 0;
    }

    /// Whether egui asked for a frame in time. Requests before one frame are
    /// one request, as in eframe.
    fn wait(&self, time: Duration) -> bool {
        let asked = self.requests.recv_timeout(time).is_ok();
        while self.requests.try_recv().is_ok() {}
        asked
    }
}

fn with_refresh_rate(input: &mut RawInput, hertz: f32) {
    let info = ViewportInfo {
        monitor_refresh_rate: Some(hertz),
        ..Default::default()
    };
    input.viewports.insert(ViewportId::ROOT, info);
}

#[test]
fn nothing_changes_so_nothing_is_drawn() {
    let event_loop = EventLoop::new();
    assert!(!event_loop.wait(QUIET));
}

#[test]
fn ten_thousand_updates_in_one_period_are_one_frame() {
    let mut event_loop = EventLoop::new();
    let signal = event_loop.frames.signal();
    for _ in 0..10_000 {
        signal.updated();
    }
    while event_loop.wait(QUIET) {
        event_loop.draw();
    }
    assert_eq!(event_loop.drawn, 1);
}

#[test]
fn an_update_while_a_frame_is_drawn_gets_the_next_frame() {
    let mut event_loop = EventLoop::new();
    let signal = event_loop.frames.signal();
    signal.updated();
    assert!(event_loop.wait(DEADLINE));
    let (ctx, frames) = (&event_loop.ctx, &mut event_loop.frames);
    frame(ctx, input(Vec::new()), |ui| {
        frames.begin_frame(ui.ctx());
        // The frame has read the state already: this change is not in it.
        signal.updated();
    });
    assert!(event_loop.wait(DEADLINE), "the update was lost");
    event_loop.draw();
    assert!(!event_loop.wait(QUIET), "a frame for nothing");
}

#[test]
fn busy_threads_get_one_frame_for_each_period_and_the_last_update_is_drawn() {
    const THREADS: u64 = 4;
    const UPDATES: u64 = 50_000;
    let mut event_loop = EventLoop::new();
    let shared = Arc::new(AtomicU64::new(0));
    let started = Instant::now();
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let (signal, shared) = (event_loop.frames.signal(), Arc::clone(&shared));
            thread::spawn(move || {
                for _ in 0..UPDATES {
                    shared.fetch_add(1, Ordering::Relaxed);
                    signal.updated();
                }
            })
        })
        .collect();
    let mut shown = 0;
    while shown < THREADS * UPDATES {
        assert!(
            event_loop.wait(DEADLINE),
            "the last update was lost: {shown}"
        );
        event_loop.draw();
        shown = shared.load(Ordering::Relaxed);
    }
    let periods = started.elapsed().as_millis() as u64 / 5 + 1;
    for worker in workers {
        must(worker.join().map_err(|_| "a worker panicked"));
    }
    assert!(
        event_loop.drawn <= periods + 1,
        "{} in {periods}",
        event_loop.drawn
    );
}

#[test]
fn every_kind_of_task_update_wakes_the_window() {
    let mut event_loop = EventLoop::new();
    let signal = event_loop.frames.signal();
    let mut orchestrator = must(Orchestrator::<u32>::start_waking(
        OrchestratorConfig::default(),
        signal,
    ));
    let (go_on, gate) = channel::<()>();
    must(orchestrator.submit(ViewId::from_raw(1), move |context| {
        context.report_progress(Progress {
            completed: 1,
            total: None,
        });
        let _ = gate.recv();
        context.send_partial(2);
        let _ = gate.recv();
        TaskOutcome::Completed(3)
    }));
    let mut seen = Vec::new();
    for _ in 0..3 {
        assert!(event_loop.wait(DEADLINE), "no wake after {seen:?}");
        event_loop.draw();
        while let Some(update) = orchestrator.try_next_update() {
            seen.push(match update.kind {
                UpdateKind::Progress(progress) => progress.completed,
                UpdateKind::Partial(part) => u64::from(part),
                UpdateKind::Finished(TaskOutcome::Completed(result)) => u64::from(result),
                UpdateKind::Finished(_) => 0,
            });
        }
        let _ = go_on.send(());
    }
    assert_eq!(seen, [1, 2, 3]);
    assert!(!event_loop.wait(QUIET), "a frame for nothing");
}

#[test]
fn a_result_that_waits_for_room_in_the_queue_still_wakes_the_window() {
    let mut event_loop = EventLoop::new();
    let signal = event_loop.frames.signal();
    let config = must(OrchestratorConfig::new(1, 1, 1));
    let mut orchestrator = must(Orchestrator::<u32>::start_waking(config, signal));
    for round in 0..50 {
        // The part fills the queue, so the result waits until a frame has
        // read the part; that frame may look for more too early.
        must(orchestrator.submit(ViewId::from_raw(1), |context| {
            context.send_partial(1);
            TaskOutcome::Completed(2)
        }));
        let mut finished = false;
        while !finished {
            assert!(event_loop.wait(DEADLINE), "no wake in round {round}");
            let mut input = input(Vec::new());
            with_refresh_rate(&mut input, 1_000.0);
            let (ctx, frames) = (&event_loop.ctx, &mut event_loop.frames);
            frame(ctx, input, |ui| {
                frames.begin_frame(ui.ctx());
                while let Some(update) = orchestrator.try_next_update() {
                    finished = matches!(update.kind, UpdateKind::Finished(_));
                }
            });
        }
    }
}

#[test]
fn the_frames_follow_the_refresh_rate_of_the_monitor() {
    let ctx = Context::default();
    let mut frames = FrameLoop::new(&ctx);
    let mut draw = |hertz| {
        let mut input = input(Vec::new());
        with_refresh_rate(&mut input, hertz);
        let started = Instant::now();
        frame(&ctx, input, |ui| frames.begin_frame(ui.ctx()));
        started.elapsed()
    };
    draw(5.0);
    assert!(draw(5.0) >= Duration::from_millis(150));
    // Moved to a fast monitor: the frames no longer take 200 ms each.
    let started = Instant::now();
    (0..10).for_each(|_| {
        draw(1_000.0);
    });
    assert!(started.elapsed() < Duration::from_millis(1_000));
}

#[test]
fn a_cancelled_task_wakes_the_window_too() {
    let mut event_loop = EventLoop::new();
    let signal = event_loop.frames.signal();
    let mut orchestrator = must(Orchestrator::<()>::start_waking(
        OrchestratorConfig::default(),
        signal,
    ));
    let view = ViewId::from_raw(1);
    must(orchestrator.submit(view, |context| {
        while !context.is_cancelled() {
            thread::sleep(Duration::from_millis(1));
        }
        TaskOutcome::Cancelled
    }));
    orchestrator.cancel(view);
    assert!(event_loop.wait(DEADLINE));
    event_loop.draw();
    let update = orchestrator.try_next_update().map(|update| update.kind);
    assert_eq!(update, Some(UpdateKind::Finished(TaskOutcome::Cancelled)));
}
