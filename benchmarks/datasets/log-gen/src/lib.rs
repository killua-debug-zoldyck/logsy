//! Deterministic synthetic log generator for Logsy tests and benchmarks.
//!
//! The same [`GeneratorConfig`] always produces byte-identical output, on any
//! machine, so a benchmark or fixture can be regenerated from its parameters
//! instead of committing large files. Output is written as a stream with
//! memory bounded by the largest single record, so multi-gigabyte files can be
//! generated.
//!
//! The format is generic timestamped text, matching the example in
//! `docs/how-it-works/parser-profiles.html`:
//!
//! ```text
//! 2026-01-01 00:00:00.000 INFO  [worker-2] CorrelationId=9c3f6bcd8a10d7e2 ProcessingTime=187ms Request completed
//! ```
//!
//! The configuration controls size, encoding, line endings, timestamps,
//! multiline stack traces, long lines, malformed records and out-of-order
//! events. [`write_scenario`] writes before/after snapshots of rotation,
//! truncation and replacement. The [`GenerationSummary`] reports ground-truth
//! counts that tests can assert against.
//!
//! Timestamps are written without a zone and computed as UTC.

mod civil_time;
mod config;
mod encoder;
mod generator;
mod output_file;
mod record;
mod rng;
mod scenario;
mod vocabulary;

pub use config::{ConfigError, Encoding, GeneratorConfig, LineEnding};
pub use generator::{GenerateError, GenerationSummary, generate};
pub use output_file::write_file;
pub use scenario::{ScenarioKind, write_scenario};
