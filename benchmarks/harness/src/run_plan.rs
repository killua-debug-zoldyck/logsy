use crate::{BenchError, CacheState};

/// Most runs of one workload: a guard against a mistyped number.
pub const MAX_RUNS: u32 = 1_000;

/// How often a workload runs, and the cache state each run starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunPlan {
    runs: u32,
    cache: CacheState,
}

impl RunPlan {
    /// `runs` runs, each starting with the dataset `cache`d as given.
    ///
    /// # Errors
    ///
    /// Returns [`BenchError::InvalidWorkload`] if `runs` is outside
    /// `1..=MAX_RUNS`.
    pub fn new(runs: u32, cache: CacheState) -> Result<Self, BenchError> {
        if (1..=MAX_RUNS).contains(&runs) {
            Ok(Self { runs, cache })
        } else {
            Err(BenchError::invalid(format!(
                "the number of runs is {runs}; it must be 1 to {MAX_RUNS}"
            )))
        }
    }

    /// The number of runs.
    pub fn runs(&self) -> u32 {
        self.runs
    }

    /// The cache state each run starts from.
    pub fn cache(&self) -> CacheState {
        self.cache
    }
}
