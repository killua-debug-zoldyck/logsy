//! Live monitoring stress test: writer threads append, rotate by
//! rename, copy-truncate and lose access while one `SourceMonitor` follows
//! every source, and no record may be lost or delivered twice under the
//! supported conditions (see `scenarios.rs`).
//!
//! The default run is short for CI. Set `LOGSY_STRESS_ROUNDS` (default 3)
//! for a longer run, for example `LOGSY_STRESS_ROUNDS=200`.

mod check;
mod scenarios;
mod support;
mod writers;
