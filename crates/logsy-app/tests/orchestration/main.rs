//! Integration tests for task orchestration, orchestrated search
//! and folder search, built as one test binary so the shared
//! helpers compile once.

mod bounded_queues;
mod cancellation;
mod completion;
mod config;
mod directory_search;
mod panics;
mod partial_results;
mod progress;
mod search_tasks;
mod shutdown;
mod stale_results;
mod support;
