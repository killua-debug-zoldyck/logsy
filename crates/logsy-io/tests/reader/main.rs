//! Integration tests for the positioned reader, built as one test binary so
//! the shared helpers compile once.

mod content;
mod end_of_file;
mod errors;
mod frozen;
mod large_offsets;
mod limits;
mod long_path;
mod reopen;
mod support;
mod thread_safety;
