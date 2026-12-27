//! Integration tests for the search engine (M2), built as one test binary so
//! the shared helpers compile once.

mod cancellation;
mod context;
mod literal;
mod parallel;
mod path_search;
mod query;
mod regex;
mod regex_limits;
mod results;
mod segments;
mod source_search;
mod support;
