//! Integration tests for the synthetic log generator, built as one test binary
//! so the shared helpers compile once.

mod cli;
mod config_validation;
mod content;
mod determinism;
mod encoding;
mod line_endings;
mod malformed;
mod scenarios;
mod size;
mod support;
mod timestamps;
