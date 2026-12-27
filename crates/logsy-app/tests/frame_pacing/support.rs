//! Shared helpers: an injected clock in milliseconds.

use std::fmt::Display;
use std::time::{Duration, Instant};

use logsy_app::{FrameAction, FramePacer, RefreshRate};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// 100 Hz: one frame every 10 ms.
pub fn rate() -> RefreshRate {
    must(RefreshRate::from_millihertz(100_000))
}

/// A pacer and a clock that only the test moves.
pub struct Paced {
    pub pacer: FramePacer,
    zero: Instant,
}

impl Paced {
    pub fn new() -> Self {
        Self {
            pacer: FramePacer::new(rate()),
            // Far from the platform's zero, so the clock can go back.
            zero: Instant::now() + Duration::from_secs(3600),
        }
    }

    pub fn at(&self, millis: u64) -> Instant {
        self.zero + Duration::from_millis(millis)
    }

    /// What to do at `millis`, as "draw", "idle" or the time to draw at.
    pub fn next(&mut self, millis: u64) -> String {
        match self.pacer.next_action(self.at(millis)) {
            FrameAction::Draw => "draw".to_owned(),
            FrameAction::Idle => "idle".to_owned(),
            FrameAction::WaitUntil(at) => {
                format!("at {}", at.duration_since(self.zero).as_millis())
            }
        }
    }

    /// The same with a frame requested first.
    pub fn requested(&mut self, millis: u64) -> String {
        self.pacer.request_frame();
        self.next(millis)
    }
}
