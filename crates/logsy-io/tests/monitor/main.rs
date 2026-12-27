//! Integration tests for monitoring sources by bounded polling and
//! reconciling missed notifications, built as one test binary so
//! the shared helpers compile once.

mod config;
mod monitor;
mod schedule;
mod support;
