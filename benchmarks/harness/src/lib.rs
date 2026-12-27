//! Opt-in benchmark harness for Logsy's engine crates.
//!
//! Each workload runs one engine operation several times on a synthetic file
//! made by `log-gen` (or on synthetic samples) and returns a typed
//! [`Report`]: what was measured, with which parameters, and the minimum,
//! median, 95th percentile and maximum over the runs. The `logsy-bench`
//! binary prints it; the scripts in `benchmarks/scenarios/` add the hardware
//! and the peak working set, which this crate cannot read without `unsafe`
//! code.
//!
//! Measurements are only meaningful in a release build on an otherwise idle
//! machine, and are indicative for the one machine they ran on. They are
//! never run by `cargo test` or CI: the tests check only that each workload
//! does the work it reports.

mod aggregate_workload;
mod bench_error;
mod cache_state;
mod external_command;
mod goto_workload;
mod index_workload;
mod measurements;
mod merge_workload;
mod opened_source;
mod report;
mod run_plan;
mod search_workload;
mod spread_sequence;
mod synthetic_events;

pub use aggregate_workload::{AggregateWorkload, run_aggregate};
pub use bench_error::BenchError;
pub use cache_state::CacheState;
pub use external_command::{ExternalCommand, run_external};
pub use goto_workload::{GotoWorkload, run_goto};
pub use index_workload::{IndexWorkload, run_index};
pub use measurements::Measurements;
pub use merge_workload::{MergeWorkload, run_merge};
pub use report::Report;
pub use run_plan::{MAX_RUNS, RunPlan};
pub use search_workload::{SearchPattern, SearchWorkload, run_search};
