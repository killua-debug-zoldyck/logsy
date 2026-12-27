//! Ceilings of limits that both an engine and `settings.toml` check.
//!
//! The settings crate (`logsy-platform`) refuses a value above an engine's
//! ceiling when the file loads, so it must know the ceiling without
//! depending on that engine. Each ceiling is defined here once; the engine
//! re-exports it under its own name.

/// Largest result cap: the most matches one search keeps for display, which
/// bounds result memory at about 480 MB. `logsy-search` re-exports it as
/// `MAX_RESULT_CAP` and `search.result_cap` may not exceed it.
pub const MAX_RESULT_CAP: u64 = 10_000_000;

/// Largest reorder window of the timeline merge, in milliseconds: 24 hours.
/// `logsy-parser`'s `MAX_REORDER_WINDOW` is this length, and
/// `timeline.reorder_window_ms` may not exceed it.
pub const MAX_REORDER_WINDOW_MS: u64 = 24 * 60 * 60 * 1000;
