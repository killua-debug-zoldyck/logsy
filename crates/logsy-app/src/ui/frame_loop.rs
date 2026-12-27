use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::Context;

use crate::{FrameAction, FramePacer, RefreshRate, UpdateSignal};

/// Connects [`UpdateSignal`] and [`FramePacer`] to egui.
///
/// egui draws when it is asked to: by input, or by a change that a worker
/// thread reports through [`signal`](Self::signal). Nothing else asks, so an
/// unchanged window draws no frame. Each frame calls
/// [`begin_frame`](Self::begin_frame) first, which holds the frame back until
/// its refresh period begins. That is what the driver's vsync does as well,
/// when it works; with it, there is nothing left to wait for.
pub struct FrameLoop {
    signal: Arc<UpdateSignal>,
    pacer: FramePacer,
}

impl FrameLoop {
    /// A loop whose signal asks `ctx` for a frame.
    pub fn new(ctx: &Context) -> Self {
        let ctx = ctx.clone();
        let signal = UpdateSignal::new(move || {
            // For a delay of zero, egui draws a second frame to let things
            // settle. New data needs only the one.
            ctx.request_repaint_after(Duration::from_nanos(1));
        });
        Self {
            signal: Arc::new(signal),
            pacer: FramePacer::new(RefreshRate::default()),
        }
    }

    /// Where worker threads report that something visible changed.
    pub fn signal(&self) -> Arc<UpdateSignal> {
        Arc::clone(&self.signal)
    }

    /// Call it first in every frame, before reading shared state. It returns
    /// when the frame may be drawn, after at most one refresh period.
    ///
    /// Call it while egui runs the frame, not before: egui forgets requests
    /// for a frame when that frame begins, so a change reported between the
    /// two would wake nobody.
    pub fn begin_frame(&mut self, ctx: &Context) {
        // eframe reads it from the monitor that the window is on now.
        let hertz = ctx.input(|input| input.viewport().monitor_refresh_rate);
        self.pacer.set_refresh_rate(refresh_rate(hertz));
        self.wait_for_period(Instant::now, thread::sleep);
        // After the wait: changes made meanwhile are in this frame.
        self.signal.take();
    }

    fn wait_for_period(&mut self, now: impl Fn() -> Instant, sleep: impl Fn(Duration)) {
        self.pacer.request_frame();
        loop {
            let time = now();
            match self.pacer.next_action(time) {
                FrameAction::WaitUntil(at) => sleep(at.saturating_duration_since(time)),
                FrameAction::Draw | FrameAction::Idle => return,
            }
        }
    }
}

/// The refresh rate that the system reports in hertz, or the default if it
/// reports none or one that no display has.
fn refresh_rate(hertz: Option<f32>) -> RefreshRate {
    let millihertz = hertz.map(|hertz| (hertz * 1_000.0).round() as u32);
    millihertz
        .and_then(|rate| RefreshRate::from_millihertz(rate).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn the_reported_rate_is_used_and_a_useless_one_is_not() {
        let period = |hertz| refresh_rate(hertz).period();
        assert_eq!(period(Some(165.0)), Duration::from_nanos(6_060_606));
        assert_eq!(period(Some(59.94)), Duration::from_nanos(16_683_350));
        let fallback = RefreshRate::default().period();
        for useless in [
            None,
            Some(0.0),
            Some(1e9),
            Some(-60.0),
            Some(f32::NAN),
            Some(f32::INFINITY),
        ] {
            assert_eq!(period(useless), fallback, "{useless:?}");
        }
    }

    #[test]
    fn a_frame_waits_for_its_period_and_no_longer() {
        let mut frames = FrameLoop::new(&Context::default());
        let clock = Cell::new(Instant::now());
        let slept = Cell::new(Duration::ZERO);
        let period = RefreshRate::default().period();
        let mut frame = || {
            slept.set(Duration::ZERO);
            frames.wait_for_period(
                || clock.get(),
                |time| {
                    slept.set(slept.get() + time);
                    clock.set(clock.get() + time);
                },
            );
            slept.get()
        };
        assert_eq!(frame(), Duration::ZERO, "the first frame waits for nothing");
        assert_eq!(frame(), period);
        clock.set(clock.get() + period / 4);
        assert_eq!(frame(), period - period / 4);
        // As with vsync that works, or after a pause.
        clock.set(clock.get() + period);
        assert_eq!(frame(), Duration::ZERO);
        clock.set(clock.get() + 10 * period);
        assert_eq!(frame(), Duration::ZERO);
    }

    #[test]
    fn a_sleep_that_ends_early_is_continued() {
        let mut frames = FrameLoop::new(&Context::default());
        let start = Instant::now();
        let clock = Cell::new(start);
        let short = Duration::from_millis(1);
        frames.wait_for_period(|| clock.get(), |_| {});
        frames.wait_for_period(|| clock.get(), |_| clock.set(clock.get() + short));
        assert!(clock.get() - start >= RefreshRate::default().period());
    }
}
