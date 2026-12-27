//! Shared contract types for Logsy.
//!
//! This crate defines how Logsy identifies original evidence: which
//! [source](SourceId), which [file generation](FileGeneration) of that source,
//! and which [byte span](ByteSpan) within that generation. Together these form
//! [`Provenance`]. Terms follow `docs/how-it-works/glossary.html`. A logical event (one log
//! record, possibly several physical lines) is an [`EventRef`]: the
//! provenance of its full byte span and its [`LineRange`].
//!
//! # Contracts
//!
//! - **Offsets** are 64-bit positions in the original, undecoded bytes of one
//!   file generation. They never refer to transcoded text.
//! - **Spans** are half-open `[start, end)` and always satisfy `start <= end`;
//!   [`ByteSpan::new`] rejects anything else.
//! - **Generations** order the identities of one source over time. An offset
//!   or span is meaningful only together with its source and generation:
//!   after rotation, replacement or truncation the same offset names different
//!   bytes.
//! - **Errors** produced here are [`ModelError`]. Each engine crate owns its
//!   own typed error and wraps `ModelError` where it needs to propagate one.
//! - **Ceilings** [`MAX_RESULT_CAP`] and [`MAX_REORDER_WINDOW_MS`] are each
//!   enforced by an engine and checked in `settings.toml`, whose crate does
//!   not depend on that engine, so they are defined here once.
//!
//! # Ownership
//!
//! Every identifying type is a small `Copy` value with no borrowed or shared
//! state, so it can be passed by value across worker threads and bounded
//! channels (see ADR 0002). The one exception is [`CancellationToken`]: its
//! clones share one atomic flag, which is how an orchestrator reaches the
//! engine running a request. Apart from that token's shared flag, this crate
//! allocates nothing, and it performs no I/O.
//!
//! The values are minted elsewhere: whoever opens sources assigns
//! [`SourceId`]s, and whoever tracks a source's file identity advances its
//! [`FileGeneration`]. This crate only guarantees that the values, once
//! minted, compare and order correctly.
//!
//! This crate depends on no other Logsy crate and on no UI framework.

mod byte_offset;
mod byte_span;
mod cancellation_token;
mod event_ref;
mod file_generation;
mod limit_ceilings;
mod line_range;
mod model_error;
mod provenance;
mod source_id;

pub use byte_offset::ByteOffset;
pub use byte_span::ByteSpan;
pub use cancellation_token::CancellationToken;
pub use event_ref::EventRef;
pub use file_generation::FileGeneration;
pub use limit_ceilings::{MAX_REORDER_WINDOW_MS, MAX_RESULT_CAP};
pub use line_range::LineRange;
pub use model_error::ModelError;
pub use provenance::Provenance;
pub use source_id::SourceId;
