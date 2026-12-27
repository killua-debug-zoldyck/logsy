//! Times between frames and from a key to its frame, and how they are
//! printed.

use std::time::{Duration, Instant};

use eframe::egui::{Event, Key, Modifiers};

/// Frames left out at the start of a recording: they include its start.
const WARM_UP: usize = 10;

/// Prints percentiles of `millis`, without the first `warm_up` of them.
pub(crate) fn report(what: &str, millis: &mut Vec<f64>, warm_up: usize) {
    millis.drain(..millis.len().min(warm_up));
    millis.sort_by(f64::total_cmp);
    let at = |part: f64| {
        let index = (millis.len() as f64 * part) as usize;
        millis.get(index).or(millis.last()).copied().unwrap_or(0.0)
    };
    println!(
        "{what}: {} frames, p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, most {:.2} ms",
        millis.len(),
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    );
}

/// The times between frames for a while: of `scroll`, which asks for every
/// frame, or of `watch`, which only looks at the frames that come.
pub(crate) struct Recording {
    pub(crate) what: &'static str,
    pub(crate) until: Instant,
    last: Option<Instant>,
    pub(crate) between: Vec<f64>,
}

impl Recording {
    pub(crate) fn new(what: &'static str, time: Duration) -> Self {
        Self {
            what,
            until: Instant::now() + time,
            last: None,
            between: Vec::new(),
        }
    }

    /// Counts a frame that begins now. Returns whether the time is over,
    /// after printing what was recorded.
    pub(crate) fn frame(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last.replace(now) {
            self.between.push((now - last).as_secs_f64() * 1e3);
        }
        let over = now >= self.until;
        if over {
            report(self.what, &mut self.between, WARM_UP);
        }
        over
    }
}

/// Time between keys of `latency`, so that each is drawn before the next.
const KEY_EVERY: Duration = Duration::from_millis(50);

/// `latency`: Page Down and Page Up in turn, and for each the time from the
/// moment egui gets the key to the end of drawing the frame that takes it.
/// The way through Windows before and to the screen after is not in it.
pub(crate) struct KeyLatency {
    left: u32,
    next: Instant,
    pressed: Option<Instant>,
    samples: Vec<f64>,
}

impl KeyLatency {
    pub(crate) fn new(keys: u32) -> Self {
        Self {
            left: keys,
            next: Instant::now(),
            pressed: None,
            samples: Vec::new(),
        }
    }

    /// Adds the next key to `events` when it is due.
    pub(crate) fn press(&mut self, now: Instant, events: &mut Vec<Event>) {
        if self.pressed.is_some() || now < self.next || self.left == 0 {
            return;
        }
        let key = if self.left.is_multiple_of(2) {
            Key::PageDown
        } else {
            Key::PageUp
        };
        for pressed in [true, false] {
            events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        self.pressed = Some(now);
    }

    /// The frame is drawn. Returns how long until the next key, or `None`
    /// once every key was drawn and the times were printed.
    pub(crate) fn drawn(&mut self, now: Instant) -> Option<Duration> {
        if let Some(pressed) = self.pressed.take() {
            self.samples.push((now - pressed).as_secs_f64() * 1e3);
            self.left = self.left.saturating_sub(1);
            self.next = now + KEY_EVERY;
        }
        if self.left == 0 {
            // Every key counts: each waits for the last to be drawn.
            report("key to drawn frame", &mut self.samples, 0);
            return None;
        }
        Some(self.next.saturating_duration_since(now))
    }
}
