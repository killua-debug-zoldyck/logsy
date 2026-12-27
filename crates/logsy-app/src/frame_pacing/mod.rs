//! When the view draws a frame, and how worker threads ask for one.

mod frame_pacer;
mod refresh_rate;
mod update_signal;

pub use frame_pacer::{FrameAction, FramePacer};
pub use refresh_rate::{
    DEFAULT_REFRESH_RATE_MILLIHERTZ, InvalidRefreshRate, MAX_REFRESH_RATE_MILLIHERTZ,
    MIN_REFRESH_RATE_MILLIHERTZ, RefreshRate,
};
pub use update_signal::UpdateSignal;
