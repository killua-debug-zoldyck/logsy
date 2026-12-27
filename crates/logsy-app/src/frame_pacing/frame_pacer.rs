use std::time::Instant;

use crate::RefreshRate;

/// What the UI loop does now, from [`FramePacer::next_action`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAction {
    /// Draw a frame now.
    Draw,
    /// A frame is wanted, but the last one is less than a period old: ask
    /// again at this time.
    WaitUntil(Instant),
    /// Nothing visible changed: sleep until input or an
    /// [`UpdateSignal`](crate::UpdateSignal) wakes the loop.
    Idle,
}

/// Decides when the view draws, so that it draws only when something visible
/// changed and at most once per refresh period, whatever the graphics
/// driver's vsync does (ADR 0001, requirements 4 and 5).
///
/// Time is divided into periods that start at the last frame drawn after a
/// pause. Each period holds at most one frame, so a wake that comes late does
/// not delay the frames after it.
///
/// - **Overrun:** if a whole period passed without its frame, missed frames
///   are not made up for; periods start again at the next frame.
/// - **A clock that stands still** gives one frame.
/// - **A clock that jumps forward** (after sleep) is an overrun.
/// - **A clock that goes back** starts the periods again, so the view never
///   waits for a time far ahead.
///
/// It takes the time from its caller and never waits itself.
#[derive(Clone, Copy, Debug)]
pub struct FramePacer {
    rate: RefreshRate,
    /// Start of the period that holds the last frame. Never after the time
    /// that frame was drawn.
    period_start: Option<Instant>,
    requested: bool,
    animating: bool,
}

impl FramePacer {
    /// A pacer for a display at `rate`, with no frame wanted yet.
    pub fn new(rate: RefreshRate) -> Self {
        Self {
            rate,
            period_start: None,
            requested: false,
            animating: false,
        }
    }

    /// Something visible changed (input, new data, a resized window): one
    /// frame is wanted. Further requests before it is drawn add nothing.
    pub fn request_frame(&mut self) {
        self.requested = true;
    }

    /// Whether every period wants a frame, as while scrolling or dragging.
    pub fn set_animating(&mut self, animating: bool) {
        self.animating = animating;
    }

    /// The window is on a display with another refresh rate now. It applies
    /// to the frame that is already waiting, too.
    pub fn set_refresh_rate(&mut self, rate: RefreshRate) {
        self.rate = rate;
    }

    /// What to do at `now`. [`FrameAction::Draw`] counts as drawn: it uses up
    /// the request and the period.
    pub fn next_action(&mut self, now: Instant) -> FrameAction {
        if !(self.requested || self.animating) {
            return FrameAction::Idle;
        }
        match self.due(now) {
            Ok(period_start) => {
                self.period_start = Some(period_start);
                self.requested = false;
                FrameAction::Draw
            }
            Err(at) => FrameAction::WaitUntil(at),
        }
    }

    /// The start of the period a frame drawn at `now` is in, or the time the
    /// next period starts if this one had its frame.
    fn due(&self, now: Instant) -> Result<Instant, Instant> {
        let period = self.rate.period();
        let Some(last) = self.period_start.filter(|last| *last <= now) else {
            // The first frame, or the clock went back.
            return Ok(now);
        };
        // An overflow is beyond any time the clock can reach.
        let Some(next) = last.checked_add(period) else {
            return Ok(now);
        };
        if now < next {
            Err(next)
        } else if now.duration_since(next) < period {
            Ok(next)
        } else {
            Ok(now)
        }
    }
}
