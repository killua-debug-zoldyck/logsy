//! Shared helpers for harness tests.

use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use log_gen::{GenerationSummary, GeneratorConfig, write_file};
use logsy_bench::{CacheState, Report, RunPlan};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A generated file, removed with its folder when dropped.
pub struct Dataset {
    dir: PathBuf,
    pub path: PathBuf,
    pub summary: GenerationSummary,
}

impl Dataset {
    pub fn generate(config: &GeneratorConfig) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "logsy-bench-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&dir));
        let path = dir.join("app.log");
        let summary = must(write_file(config, &path));
        Self { dir, path, summary }
    }

    pub fn small() -> Self {
        Self::generate(&GeneratorConfig {
            target_bytes: 200 * 1024,
            ..GeneratorConfig::default()
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Dataset {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub fn plan(runs: u32) -> RunPlan {
    must(RunPlan::new(runs, CacheState::Warm))
}

/// A fact of `report`, as text.
pub fn fact<'a>(report: &'a Report, name: &str) -> &'a str {
    must(
        report
            .fact(name)
            .ok_or(format!("the report has no fact {name}: {report}")),
    )
}
