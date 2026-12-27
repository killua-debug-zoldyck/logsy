//! Integration tests for the benchmark harness: every workload does the work
//! it reports. No test asserts a duration. Built as one test binary so the
//! shared helpers compile once.

mod aggregate;
mod cli;
mod external;
mod goto_line;
mod index;
mod measurements;
mod merge;
mod search;
mod support;
