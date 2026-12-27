use std::ops::ControlFlow;
use std::path::Path;
use std::time::Instant;

use logsy_model::{CancellationToken, SourceId};
use logsy_search::{
    CaseSensitivity, DEFAULT_MAX_LINE_LEN, DEFAULT_REGEX_DFA_SIZE_LIMIT, DEFAULT_REGEX_SIZE_LIMIT,
    DEFAULT_SEARCH_CHUNK_LEN, DEFAULT_SEGMENT_LEN, LiteralPattern, Matcher, Query, RegexLimits,
    RegexPattern, ResultCap, SearchConfig, SearchMatch, SearchOutcome, SearchResults, SourceMatch,
    search_source,
};

use crate::opened_source::{mib_per_second, open};
use crate::{BenchError, Report, RunPlan};

/// One include pattern of a measured search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchPattern {
    /// Exact text.
    Literal(String),
    /// A regular expression.
    Regex(String),
}

/// Searching a whole file with one query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchWorkload {
    /// The include patterns; at least one.
    pub patterns: Vec<SearchPattern>,
    /// Whether every pattern ignores letter case.
    pub ignore_case: bool,
    /// Bytes read at a time.
    pub chunk_len: usize,
    /// Bytes of one line that are searched.
    pub max_line_len: usize,
    /// Bytes of the source in one segment searched in parallel.
    pub segment_len: usize,
    /// The lazy DFA cache limit of each regex.
    pub dfa_size_limit: usize,
    /// Keep up to this many results in a [`SearchResults`], as a view does;
    /// `None` only counts matches.
    pub keep: Option<u64>,
}

impl Default for SearchWorkload {
    fn default() -> Self {
        Self {
            patterns: Vec::new(),
            ignore_case: false,
            chunk_len: DEFAULT_SEARCH_CHUNK_LEN,
            max_line_len: DEFAULT_MAX_LINE_LEN,
            segment_len: DEFAULT_SEGMENT_LEN,
            dfa_size_limit: DEFAULT_REGEX_DFA_SIZE_LIMIT,
            keep: None,
        }
    }
}

/// Measures `compile_ms` (the query), `search_ms` (the whole file, in
/// parallel segments on every thread of Rayon's pool, reads and decoding
/// included) and `search_mib_per_s`, once per run.
///
/// # Errors
///
/// Returns a [`BenchError`] if a pattern or parameter is invalid or the file
/// cannot be read.
pub fn run_search(
    path: &Path,
    workload: &SearchWorkload,
    plan: &RunPlan,
) -> Result<Report, BenchError> {
    let config = SearchConfig::new(workload.chunk_len, workload.max_line_len)?
        .with_segment_len(workload.segment_len)?;
    let cap = workload.keep.map(ResultCap::new).transpose()?;
    let (mut compile_ms, mut search_ms, mut throughput) = (Vec::new(), Vec::new(), Vec::new());
    let (mut bytes, mut matches, mut truncated, mut kept) = (0, 0, 0, 0);
    for _ in 0..plan.runs() {
        let started = Instant::now();
        let query = compile(workload)?;
        compile_ms.push(started.elapsed().as_secs_f64() * 1e3);

        plan.cache().prepare(path)?;
        let (reader, encoding) = open(path, workload.chunk_len)?;
        let mut results = cap.map(SearchResults::new);
        let mut sink = |found: SearchMatch| {
            if let Some(results) = &mut results {
                results.insert(SourceMatch {
                    source: SourceId::from_raw(0),
                    found,
                });
            }
            ControlFlow::Continue(())
        };
        let cancel = CancellationToken::new();
        let started = Instant::now();
        let outcome = search_source(&reader, encoding, &query, &config, &cancel, &mut sink)?;
        let seconds = started.elapsed().as_secs_f64();
        let (SearchOutcome::Complete(summary)
        | SearchOutcome::Stopped(summary)
        | SearchOutcome::Cancelled(summary)) = outcome;
        search_ms.push(seconds * 1e3);
        throughput.push(mib_per_second(summary.searched_bytes, seconds));
        bytes = summary.searched_bytes;
        matches = summary.matches;
        truncated = summary.truncated_lines;
        kept = results.map_or(0, |results| results.shown());
    }
    let mut report = Report::new("search");
    report.add_fact("cache", plan.cache().name());
    report.add_fact("runs", plan.runs());
    report.add_fact("bytes", bytes);
    report.add_fact("patterns", workload.patterns.len());
    report.add_fact("ignore_case", workload.ignore_case);
    report.add_fact("chunk_len", workload.chunk_len);
    report.add_fact("max_line_len", workload.max_line_len);
    report.add_fact("segment_len", workload.segment_len);
    report.add_fact("logical_processors", logical_processors());
    report.add_fact("dfa_size_limit", workload.dfa_size_limit);
    report.add_fact("matches", matches);
    report.add_fact("truncated_lines", truncated);
    report.add_fact("kept", kept);
    report.add_metric("compile_ms", compile_ms)?;
    report.add_metric("search_ms", search_ms)?;
    report.add_metric("search_mib_per_s", throughput)?;
    Ok(report)
}

fn compile(workload: &SearchWorkload) -> Result<Query, BenchError> {
    let case = if workload.ignore_case {
        CaseSensitivity::Insensitive
    } else {
        CaseSensitivity::Sensitive
    };
    let limits = RegexLimits::new(DEFAULT_REGEX_SIZE_LIMIT, workload.dfa_size_limit)?;
    let mut include = Vec::with_capacity(workload.patterns.len());
    for pattern in &workload.patterns {
        include.push(match pattern {
            SearchPattern::Literal(text) => Matcher::literal(&LiteralPattern {
                text: text.clone(),
                case,
                whole_word: false,
            })?,
            SearchPattern::Regex(regex) => Matcher::regex(
                &RegexPattern {
                    pattern: regex.clone(),
                    case,
                },
                &limits,
            )?,
        });
    }
    Ok(Query::new(include, Vec::new())?)
}

/// The logical processors, which is how many threads Rayon's pool has unless
/// `RAYON_NUM_THREADS` says otherwise.
fn logical_processors() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
}
