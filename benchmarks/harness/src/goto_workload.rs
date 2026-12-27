use std::ops::ControlFlow;
use std::path::Path;
use std::time::Instant;

use logsy_index::{
    CheckpointInterval, DEFAULT_CHECKPOINT_INTERVAL, LineIndex, LineLookup, LineScanner,
    build_index,
};
use logsy_io::DEFAULT_MAX_READ_LEN;

use crate::opened_source::open;
use crate::spread_sequence::spread;
use crate::{BenchError, Report, RunPlan};

/// Going to lines spread over a fully indexed file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GotoWorkload {
    /// Lines between checkpoints.
    pub interval: u64,
    /// Bytes the line scanner reads at a time.
    pub chunk_len: usize,
    /// Lookups per run.
    pub lookups: u32,
}

impl Default for GotoWorkload {
    fn default() -> Self {
        Self {
            interval: DEFAULT_CHECKPOINT_INTERVAL,
            chunk_len: 64 * 1024,
            lookups: 1_000,
        }
    }
}

/// Measures `goto_us`, one value per lookup of every run: the time to find a
/// line's byte span, reads included. The index is built untimed, after which
/// the cache state is restored, so a cold run measures reads from the drive.
///
/// # Errors
///
/// Returns a [`BenchError`] if a parameter is invalid, the file has no
/// lines, or it cannot be read.
pub fn run_goto(path: &Path, workload: GotoWorkload, plan: &RunPlan) -> Result<Report, BenchError> {
    if workload.lookups == 0 {
        return Err(BenchError::invalid("at least one lookup is needed"));
    }
    let interval = CheckpointInterval::new(workload.interval)?;
    let mut micros = Vec::new();
    let (mut found, mut lines, mut lowest, mut highest) = (0_u64, 0, u64::MAX, 0);
    for _ in 0..plan.runs() {
        let index = {
            let (reader, encoding) = open(path, DEFAULT_MAX_READ_LEN)?;
            let mut index = LineIndex::new(interval, encoding);
            build_index(&reader, &mut index, DEFAULT_MAX_READ_LEN, |_| {
                ControlFlow::Continue(())
            })?;
            index
        };
        lines = index.line_count();
        if lines == 0 {
            return Err(BenchError::invalid("the file has no lines to go to"));
        }
        // No handle is open here, which a cold cache state needs.
        plan.cache().prepare(path)?;
        let (reader, _) = open(path, workload.chunk_len)?;
        let lookup = LineLookup::new(&index, &reader);
        let mut scanner = LineScanner::new(workload.chunk_len)?;
        for step in 0..u64::from(workload.lookups) {
            let line = 1 + spread(step, lines);
            let started = Instant::now();
            let span = lookup.line_span(&mut scanner, line)?;
            micros.push(started.elapsed().as_secs_f64() * 1e6);
            found += u64::from(span.is_some());
            lowest = lowest.min(line);
            highest = highest.max(line);
        }
    }
    let mut report = Report::new("goto");
    report.add_fact("cache", plan.cache().name());
    report.add_fact("runs", plan.runs());
    report.add_fact("lines", lines);
    report.add_fact("interval", workload.interval);
    report.add_fact("chunk_len", workload.chunk_len);
    report.add_fact("lines_found", found);
    report.add_fact("lowest_line", lowest);
    report.add_fact("highest_line", highest);
    report.add_metric("goto_us", micros)?;
    Ok(report)
}
