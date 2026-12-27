//! Integration tests for the sparse line index and its UTF-16
//! handling, built as one test binary so the shared helpers compile
//! once.

mod byte_scrolling;
mod cancelling;
mod chunking;
mod edge_cases;
mod following;
mod generations;
mod interval;
mod last_line;
mod line_stream;
mod mapping;
mod memory;
mod pathological;
mod progress;
mod segments;
mod support;
mod utf16;
