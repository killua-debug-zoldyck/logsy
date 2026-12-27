//! Command-line entry point for the benchmark harness. Run with no arguments
//! for usage.
//!
//! Exit codes: 0 on success, 1 if a workload fails, 2 for invalid arguments.

mod cli_args;

use std::io;
use std::process::ExitCode;

use cli_args::{Arguments, USAGE, Workload};
use logsy_bench::{
    BenchError, Report, RunPlan, run_aggregate, run_external, run_goto, run_index, run_merge,
    run_search,
};

fn main() -> ExitCode {
    let arguments = match cli_args::parse(std::env::args_os().skip(1)) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&arguments) {
        Ok(report) => {
            println!("build={}", build_profile());
            print!("{report}");
            if arguments.hold {
                println!("holding");
                let _ = io::stdin().read_line(&mut String::new());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}

fn run(arguments: &Arguments) -> Result<Report, BenchError> {
    let plan = RunPlan::new(arguments.runs, arguments.cache)?;
    match &arguments.workload {
        Workload::Index(path, workload) => run_index(path, *workload, &plan),
        Workload::Goto(path, workload) => run_goto(path, *workload, &plan),
        Workload::Search(path, workload) => run_search(path, workload, &plan),
        Workload::Aggregate(workload) => run_aggregate(*workload, &plan),
        Workload::Merge(workload) => run_merge(*workload, &plan),
        Workload::External(command) => run_external(command, &plan),
    }
}

/// Debug figures are meaningless, so every report names the build.
fn build_profile() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}
