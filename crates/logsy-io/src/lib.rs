//! Source reading for Logsy.
//!
//! [`PositionedReader`] reads any byte range of a source at a 64-bit
//! [`ByteOffset`](logsy_model::ByteOffset), from many threads at once, without
//! ever loading the whole file; [`PositionedReader::reopen`] gives another
//! handle to the same file for threads that read it in parallel. Every read
//! is bounded by [`ReadLimits`], so memory use depends on the configured
//! limit, never on the file size or on a requested span.
//!
//! # End of file
//!
//! Sources may grow while they are read. Reading at or past the current end is
//! therefore not an error: it returns fewer bytes, or none, and the caller
//! reads again later. [`PositionedReader::current_len`] reports the length at
//! the time of the call.
//!
//! # Errors
//!
//! Every failure is a [`ReadError`] that names the path and, for reads, the
//! offset. Messages never contain file content.
//!
//! # Encodings
//!
//! [`detect_source_encoding`] picks UTF-8, UTF-16 LE or UTF-16 BE from the
//! byte order mark (UTF-8 without one) unless the user overrides it, and
//! [`decode`] turns a span of source bytes into UTF-8 text. Invalid bytes
//! become U+FFFD; decoding never fails. [`decode_borrowed`] gives the same
//! text and spans without a copy when the span is valid UTF-8 ([`CowText`]).
//! The [`OffsetMap`] of each [`DecodedText`] maps every text position back to
//! the original byte offset, so provenance always refers to the undecoded
//! bytes, and it counts the invalid sequences it replaced.
//! [`character_start_at`] finds the character a byte offset falls in.
//!
//! # Growing sources
//!
//! [`AppendReader`] follows a growing source: each poll returns the bytes
//! appended since the last one, exactly once, never ending inside a
//! character, and reports a source that shrank instead of misreading it
//!.
//!
//! # Recognising a source later
//!
//! [`SourceEvidence`] is what is kept of a source that is closed: its
//! file's identity and a [`ByteDigest`] of its last bytes, never the bytes
//! themselves. Checked against the file opened again, it tells whether the
//! source only grew, or was truncated or replaced.
//!
//! # Pathological input
//!
//! Opening failures carry an [`OpenFailure`] reason with an actionable
//! message. [`read_text_prefix`] shows the start of a span of any length,
//! such as a line of gigabytes, within a bounded number of bytes and without
//! cutting a character in half.
//!
//! # Monitoring
//!
//! [`SourceMonitor`] keeps several [`FollowedSource`]s up to date by bounded,
//! adaptive polling ([`PollConfig`], [`PollSchedule`]); notifications only
//! make a source due sooner, and [`reconcile`] reads what actually changed,
//! so a missed notification is caught by the next poll. Sources whose polls
//! fail (an unreachable share) are retried with bounded backoff
//! ([`RetryPolicy`]), at most one retry attempt per tick, and each source's
//! [`SourceStatus`] is reported.
//!
//! This crate depends on `logsy-model` and `logsy-platform`, and on no UI
//! framework.

mod append_reader;
mod byte_digest;
mod character_boundary;
mod character_start;
mod cow_text;
mod decoder;
mod encoding_detection;
mod follow_event;
mod followed_source;
mod offset_map;
mod poll_config;
mod poll_schedule;
mod positioned_reader;
mod read_error;
mod read_limits;
mod reconcile;
mod retry_policy;
mod source_encoding;
mod source_evidence;
mod source_monitor;
mod source_status;
mod text_prefix;

pub use append_reader::{AppendReader, Appended};
pub use byte_digest::ByteDigest;
pub use character_start::character_start_at;
pub use cow_text::{CowText, decode_borrowed};
pub use decoder::{DecodedText, decode};
pub use encoding_detection::{ResolvedEncoding, detect_source_encoding, resolve_encoding};
pub use follow_event::{FollowEvent, ResetReason};
pub use followed_source::{FollowedSource, TRUNCATION_ANCHOR_LEN};
/// Types of `logsy-platform` in this crate's API, and [`PathReach`] for those
/// who open paths from a file.
pub use logsy_platform::{
    FileId, FileIdentity, FileSnapshot, IdentityCheck, IdentityQuality, OpenFailure, PathIdentity,
    PathReach,
};
pub use offset_map::OffsetMap;
pub use poll_config::{
    DEFAULT_MAX_POLL_INTERVAL, DEFAULT_MAX_POLLS_PER_RECONCILE, DEFAULT_MIN_POLL_INTERVAL,
    MAX_POLL_INTERVAL_CEILING, MAX_POLLS_PER_RECONCILE_CEILING, MIN_POLL_INTERVAL_FLOOR,
    PollConfig, PollConfigError,
};
pub use poll_schedule::PollSchedule;
pub use positioned_reader::PositionedReader;
pub use read_error::ReadError;
pub use read_limits::{DEFAULT_MAX_READ_LEN, MAX_READ_LEN_CEILING, ReadLimits};
pub use reconcile::{ReconcileOutcome, reconcile};
pub use retry_policy::{
    DEFAULT_MAX_RETRY_ATTEMPTS, DEFAULT_RETRY_INITIAL_DELAY, DEFAULT_RETRY_MAX_DELAY,
    MAX_RETRY_ATTEMPTS_CEILING, MAX_RETRY_DELAY_CEILING, MIN_RETRY_DELAY_FLOOR, RetryPolicy,
    RetryPolicyError,
};
pub use source_encoding::{EncodingChoice, SourceEncoding};
pub use source_evidence::{EvidenceCheck, SourceEvidence};
pub use source_monitor::{MonitorReport, SourceMonitor};
pub use source_status::SourceStatus;
pub use text_prefix::{TextPrefix, read_text_prefix};
