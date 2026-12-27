//! Search engine for Logsy.
//!
//! A [`Matcher`] is compiled from a pattern: a [`LiteralPattern`] (exact
//! text, case-sensitive or not, optionally whole words) or a
//! [`RegexPattern`] (a regular expression in the `regex` crate's syntax,
//! which guarantees matching time linear in the line length). A [`Query`]
//! combines one or more include patterns with exclude patterns (exclusion
//! wins; see its precedence rules), and [`search_source`] runs it over every
//! physical line of one source and reports each match as a [`SearchMatch`]
//! located by original source bytes, so a match in a UTF-16 file points at
//! its code units.
//!
//! # Parallel segments
//!
//! [`search_source`] splits one source into segments of
//! [`SearchConfig::segment_len`] bytes and searches them in parallel on
//! Rayon's global pool, every thread of it; a line belongs to the segment
//! where it starts. The calling thread searches the first segment itself and
//! hands matches to the sink in source order, with exact line numbers, so the
//! sink sees what one thread would have found, as soon. At most as many
//! segments as the pool has threads are searched or waiting at once, each
//! keeping a bounded number of matches and reading through a handle of its
//! own to the same file where one can be had.
//!
//! # Lines
//!
//! Patterns match within one physical line, terminator excluded; a pattern
//! containing a line break is rejected with [`PatternError`] rather than run
//! with silent misses (multiline search is deferred). Lines come from
//! `logsy_index::LineStream`, so read-chunk boundaries never split a match.
//! A line longer than [`SearchConfig::max_line_len`] is searched only in its
//! first bytes and counted in [`SearchSummary::truncated_lines`].
//!
//! # Progressive results
//!
//! A search reports each match and its progress to a [`SearchSink`] as it
//! goes. [`SearchResults`] keeps the first [`ResultCap`] matches in canonical
//! order (source, then position) whatever order they arrive in, counts every
//! match, offers deterministic navigation, and yields the [`CapNotice`]
//! ("showing N of M") whenever matches exceed the cap.
//!
//! # Several sources
//!
//! [`search_sources`] searches many sources in parallel on Rayon's global
//! pool, each in its own parallel segments on the same pool, reporting each
//! source once, failures included, while
//! [`SearchResults`] keeps the same results whatever order they finish in.
//! Which files to search is decided by the caller, for example with
//! `logsy_platform::walk_directory`.
//!
//! # Context and refinement
//!
//! [`match_context`] reads the lines before and after a match, and
//! [`refine_lines`] searches within earlier results by running a new query
//! on just their lines. Every match carries its line number and byte spans,
//! which locate the same line through `logsy-index` lookups by number or by
//! offset: the jump to the original source.
//!
//! # Highlighting
//!
//! A [`Highlighter`] runs ordered rules on one line as it is drawn
//! and says which rule each part of the line belongs to: the earlier rule
//! wins.
//!
//! # Cancellation
//!
//! Searches take a `logsy_model::CancellationToken` and return
//! [`SearchOutcome::Cancelled`] at their next check: before every line and
//! every read, so latency is bounded by one line or one read chunk
//! (ADR 0002). [`search_path`] opens a source by path for orchestrated tasks.
//!
//! # Resources
//!
//! Memory is bounded by [`SearchConfig`] and the number of segments at once,
//! never by file size, and each regex
//! by [`RegexLimits`]: one that would compile above its size limit is
//! rejected with [`PatternError::RegexTooBig`], and regexes that need a line
//! break are rejected like literal patterns that contain one. Defaults are
//! provisional until the benchmarks.
//!
//! This crate depends on `logsy-model`, `logsy-io`, `logsy-index` and the
//! `regex`, `regex-syntax` and `rayon` crates, and on no UI framework.

mod cap_notice;
mod context_request;
mod highlight_limit;
mod highlighter;
mod line_break_check;
mod line_matching;
#[cfg(test)]
mod line_matching_tests;
mod literal_matcher;
mod literal_pattern;
mod match_context;
mod matcher;
mod passing_on;
mod path_search;
mod pattern_error;
mod query;
mod refine;
mod regex_compile;
mod regex_limits;
mod regex_matcher;
mod regex_pattern;
mod result_cap;
mod search_config;
mod search_error;
mod search_match;
mod search_results;
mod search_sink;
mod segment_buffer;
mod segment_readers;
mod segment_search;
mod source_match;
mod source_search;
mod source_set_search;

pub use cap_notice::{CapNotice, grouped_digits};
pub use context_request::{ContextRequest, MAX_CONTEXT_LINES};
pub use highlight_limit::{DEFAULT_MAX_HIGHLIGHT_LEN, HighlightLimit, MAX_HIGHLIGHT_LEN_CEILING};
pub use highlighter::{HighlightSpan, Highlighter, LineHighlights, MAX_HIGHLIGHT_RULES};
pub use literal_pattern::{CaseSensitivity, LiteralPattern};
pub use match_context::{ContextLine, MatchContext, match_context};
pub use matcher::Matcher;
pub use path_search::search_path;
pub use pattern_error::PatternError;
pub use query::{MAX_QUERY_PATTERNS, Query};
pub use refine::refine_lines;
pub use regex_compile::compile_regex;
pub use regex_limits::{
    DEFAULT_REGEX_DFA_SIZE_LIMIT, DEFAULT_REGEX_SIZE_LIMIT, MAX_REGEX_SIZE_LIMIT,
    MIN_REGEX_SIZE_LIMIT, RegexLimits,
};
pub use regex_pattern::RegexPattern;
pub use result_cap::{DEFAULT_RESULT_CAP, MAX_RESULT_CAP, ResultCap};
pub use search_config::{
    DEFAULT_MAX_LINE_LEN, DEFAULT_SEARCH_CHUNK_LEN, DEFAULT_SEGMENT_LEN, MAX_LINE_LEN_CEILING,
    MAX_SEARCH_CHUNK_LEN, MAX_SEGMENT_LEN, SearchConfig,
};
pub use search_error::SearchError;
pub use search_match::SearchMatch;
pub use search_results::SearchResults;
pub use search_sink::{SearchProgress, SearchSink};
pub use source_match::SourceMatch;
pub use source_search::{SearchOutcome, SearchSummary, search_source};
pub use source_set_search::{SearchSource, SourceReport, search_sources};
