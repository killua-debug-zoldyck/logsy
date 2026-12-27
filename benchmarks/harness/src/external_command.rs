use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::{BenchError, Report, RunPlan};

/// Another program's command line, measured on the same dataset.
///
/// Logsy never downloads or installs the program: the user names one that is
/// already installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalCommand {
    /// The executable.
    pub program: PathBuf,
    /// Its arguments, passed as they are.
    pub args: Vec<OsString>,
    /// The dataset the program reads, so each run starts from the plan's
    /// cache state.
    pub cached_file: Option<PathBuf>,
}

/// Measures `wall_ms`, from starting the program to its exit, once per run.
/// Its output is discarded. Exit codes are reported, not judged: search tools
/// use them for "no match".
///
/// # Errors
///
/// Returns a [`BenchError`] if the program cannot be started or the cached
/// file cannot be read.
pub fn run_external(command: &ExternalCommand, plan: &RunPlan) -> Result<Report, BenchError> {
    let failed = |source| BenchError::External {
        program: command.program.clone(),
        source,
    };
    let mut wall_ms = Vec::new();
    let mut exit_codes = Vec::new();
    for _ in 0..plan.runs() {
        if let Some(file) = &command.cached_file {
            plan.cache().prepare(file)?;
        }
        let started = Instant::now();
        let status = Command::new(&command.program)
            .args(&command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(failed)?;
        wall_ms.push(started.elapsed().as_secs_f64() * 1e3);
        exit_codes.push(
            status
                .code()
                .map_or_else(|| "none".to_owned(), |code| code.to_string()),
        );
    }
    let mut report = Report::new("external");
    report.add_fact("runs", plan.runs());
    if let Some(file) = &command.cached_file {
        let metadata = fs::metadata(file).map_err(|source| BenchError::Dataset {
            path: file.clone(),
            source,
        })?;
        report.add_fact("cache", plan.cache().name());
        report.add_fact("bytes", metadata.len());
    }
    report.add_fact("exit_codes", exit_codes.join(","));
    report.add_metric("wall_ms", wall_ms)?;
    Ok(report)
}
