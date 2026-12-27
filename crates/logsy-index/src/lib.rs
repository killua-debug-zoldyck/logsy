//! Sparse, checkpointed line index for Logsy.
//!
//! A [`LineIndex`] maps 1-based physical line numbers to byte offsets for one
//! file generation. It stores only the start of every N-th line (a
//! checkpoint, N being the [`CheckpointInterval`]), so its memory is
//! `8 × lines / N` bytes rather than 8 bytes per line; any other line is found
//! by scanning forward from the nearest checkpoint ([`LineLookup`]).
//!
//! The index is built incrementally: [`build_index`] reads the source in
//! bounded chunks, reports progress after each and can be stopped between
//! chunks and resumed. A partially built index answers queries for the bytes
//! it has seen. Before the index reaches an offset, [`LineScanner`] finds line
//! boundaries around any byte offset directly, so a view can scroll by byte
//! offset while indexing proceeds. [`LineStream`] reads every line in order
//! with bounded memory, for consumers such as search that visit each line
//! once.
//!
//! # Lines
//!
//! A physical line ends with LF, CRLF or the end of the source (see
//! `docs/how-it-works/glossary.html`); a lone CR is content. Line spans exclude the
//! terminator. Terminators are code units of the source's encoding, which
//! the caller resolves with `logsy_io::detect_source_encoding` and passes to
//! [`LineIndex::new`] and the [`LineScanner`] methods: in UTF-8 LF is the byte
//! 0x0A; in UTF-16 it is the code unit 0x000A at a code-unit boundary
//! counted from the content start, so a 0x0A byte inside another character
//! is content. The first line starts after any byte order mark, so every
//! line span decodes with `logsy_io::decode` to the line's text.
//!
//! # Followed sources
//!
//! A [`FollowedIndex`] holds the index of a followed source's current file
//! generation. When `logsy_io::FollowedSource` reports a truncation,
//! rotation or replacement, the index is reset to the new generation, and
//! anything that names an older generation is rejected with
//! [`IndexError::StaleGeneration`], so no index ever describes a replaced
//! or truncated generation. A [`LineIndex`] used directly still reports a
//! source that shrank under it as [`IndexError::SourceChanged`]; the caller
//! then polls the follower, which starts the new generation.
//!
//! This crate depends on `logsy-model` and `logsy-io`, and on no UI framework.

mod checkpoint_interval;
mod checkpoint_list;
mod followed_index;
mod index_builder;
mod index_error;
mod line_index;
mod line_lookup;
mod line_scanner;
mod line_stream;
mod line_terminators;

pub use checkpoint_interval::{
    CheckpointInterval, DEFAULT_CHECKPOINT_INTERVAL, MAX_CHECKPOINT_INTERVAL,
};
pub use followed_index::FollowedIndex;
pub use index_builder::{BuildOutcome, BuildProgress, build_index};
pub use index_error::IndexError;
pub use line_index::LineIndex;
pub use line_lookup::LineLookup;
pub use line_scanner::{BoundarySearch, LineScanner};
pub use line_stream::{LineStream, NextLine, StreamLine};
