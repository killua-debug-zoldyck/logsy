use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use logsy_analytics::AggregationError;
use logsy_index::IndexError;
use logsy_io::ReadError;
use logsy_parser::MergeConfigError;
use logsy_search::{PatternError, SearchError};

/// Why a workload could not be measured.
#[derive(Debug)]
#[non_exhaustive]
pub enum BenchError {
    /// A parameter of the workload is not usable; the message says which
    /// and why.
    InvalidWorkload(String),
    /// The dataset could not be read to put it in the wanted cache state.
    Dataset {
        /// The dataset.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// An external program could not be run.
    External {
        /// The program.
        program: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// Opening or reading the dataset failed.
    Read(ReadError),
    /// Indexing or looking up a line failed.
    Index(IndexError),
    /// The search failed or its limits are invalid.
    Search(SearchError),
    /// A search pattern does not compile.
    Pattern(PatternError),
    /// The aggregation limits or buckets are invalid.
    Aggregation(AggregationError),
    /// The merge configuration is invalid.
    Merge(MergeConfigError),
}

impl BenchError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidWorkload(message.into())
    }
}

impl fmt::Display for BenchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWorkload(message) => formatter.write_str(message),
            Self::Dataset { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::External { program, source } => write!(
                formatter,
                "could not run {}: {source}; the program must already be installed",
                program.display()
            ),
            Self::Read(source) => source.fmt(formatter),
            Self::Index(source) => source.fmt(formatter),
            Self::Search(source) => source.fmt(formatter),
            Self::Pattern(source) => source.fmt(formatter),
            Self::Aggregation(source) => source.fmt(formatter),
            Self::Merge(source) => source.fmt(formatter),
        }
    }
}

impl Error for BenchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidWorkload(_) => None,
            Self::Dataset { source, .. } | Self::External { source, .. } => Some(source),
            Self::Read(source) => Some(source),
            Self::Index(source) => Some(source),
            Self::Search(source) => Some(source),
            Self::Pattern(source) => Some(source),
            Self::Aggregation(source) => Some(source),
            Self::Merge(source) => Some(source),
        }
    }
}

impl From<ReadError> for BenchError {
    fn from(source: ReadError) -> Self {
        Self::Read(source)
    }
}

impl From<IndexError> for BenchError {
    fn from(source: IndexError) -> Self {
        Self::Index(source)
    }
}

impl From<SearchError> for BenchError {
    fn from(source: SearchError) -> Self {
        Self::Search(source)
    }
}

impl From<PatternError> for BenchError {
    fn from(source: PatternError) -> Self {
        Self::Pattern(source)
    }
}

impl From<AggregationError> for BenchError {
    fn from(source: AggregationError) -> Self {
        Self::Aggregation(source)
    }
}

impl From<MergeConfigError> for BenchError {
    fn from(source: MergeConfigError) -> Self {
        Self::Merge(source)
    }
}
