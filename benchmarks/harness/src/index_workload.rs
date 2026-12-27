use std::ops::ControlFlow;
use std::path::Path;
use std::time::Instant;

use logsy_index::{CheckpointInterval, DEFAULT_CHECKPOINT_INTERVAL, LineIndex, build_index};
use logsy_io::DEFAULT_MAX_READ_LEN;

use crate::opened_source::{mib_per_second, open};
use crate::{BenchError, Report, RunPlan};

/// Opening a file and indexing all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexWorkload {
    /// Lines between checkpoints.
    pub interval: u64,
    /// Bytes read at a time.
    pub chunk_len: usize,
}

impl Default for IndexWorkload {
    fn default() -> Self {
        Self {
            interval: DEFAULT_CHECKPOINT_INTERVAL,
            chunk_len: DEFAULT_MAX_READ_LEN,
        }
    }
}

/// Measures `open_ms` (open and detect the encoding), `index_ms` (the whole
/// index, reads included) and `index_mib_per_s`, once per run, and reports
/// the index's `lines` and `index_heap_bytes`.
///
/// # Errors
///
/// Returns a [`BenchError`] if a parameter is invalid or the file cannot be
/// read.
pub fn run_index(
    path: &Path,
    workload: IndexWorkload,
    plan: &RunPlan,
) -> Result<Report, BenchError> {
    let interval = CheckpointInterval::new(workload.interval)?;
    let (mut open_ms, mut index_ms, mut throughput) = (Vec::new(), Vec::new(), Vec::new());
    let (mut bytes, mut lines, mut heap_bytes) = (0, 0, 0);
    for _ in 0..plan.runs() {
        plan.cache().prepare(path)?;
        let started = Instant::now();
        let (reader, encoding) = open(path, workload.chunk_len)?;
        open_ms.push(started.elapsed().as_secs_f64() * 1e3);

        let started = Instant::now();
        let mut index = LineIndex::new(interval, encoding);
        build_index(&reader, &mut index, workload.chunk_len, |_| {
            ControlFlow::Continue(())
        })?;
        let seconds = started.elapsed().as_secs_f64();
        index_ms.push(seconds * 1e3);
        bytes = index.indexed_bytes();
        throughput.push(mib_per_second(bytes, seconds));
        lines = index.line_count();
        heap_bytes = index.heap_bytes();
    }
    let mut report = Report::new("index");
    report.add_fact("cache", plan.cache().name());
    report.add_fact("runs", plan.runs());
    report.add_fact("bytes", bytes);
    report.add_fact("lines", lines);
    report.add_fact("interval", workload.interval);
    report.add_fact("chunk_len", workload.chunk_len);
    report.add_fact("index_heap_bytes", heap_bytes);
    report.add_metric("open_ms", open_ms)?;
    report.add_metric("index_ms", index_ms)?;
    report.add_metric("index_mib_per_s", throughput)?;
    Ok(report)
}
