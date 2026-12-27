//! Parser profiles for Logsy.
//!
//! A [`ParserProfile`] tells Logsy how to read one log format: where each
//! event's timestamp and severity are, which named fields to extract, and
//! where one logical event ends and the next begins. Profiles are TOML
//! documents in a versioned schema
//! ([`PROFILE_SCHEMA_VERSION`]) described in `docs/how-it-works/parser-profiles.html`.
//!
//! # Untrusted input
//!
//! Profiles are user-supplied or shared, so [`ParserProfile::parse`] treats
//! them as untrusted:
//!
//! - the text is bounded by [`ProfileLimits`] before it is parsed, and the
//!   number of fields is bounded too;
//! - every key is checked: unknown keys (often typos) are rejected, as are
//!   missing required keys and values of the wrong type;
//! - every pattern compiles within validated `logsy_search::RegexLimits`,
//!   must not ask for a line break (patterns run on one physical line), and
//!   must contain the named capture group that holds its value;
//! - timestamp formats are validated by [`TimestampFormat::parse`].
//!
//! The first problem is returned as a [`ProfileError`] naming the key's
//! dotted path and its line and column in the text, with a message that says
//! how to fix it.
//!
//! # Built-in profiles
//!
//! [`BuiltinProfile`] lists the profiles Logsy ships for common formats;
//! each is ordinary profile text embedded in the binary and loaded with
//! [`ParserProfile::parse`].
//!
//! # Extraction
//!
//! [`TimestampRule::extract`] and [`SeverityRule::extract`] read one physical
//! line. A timestamp becomes a [`ParsedTimestamp`]: a [`UtcTimestamp`] when
//! the text names an instant (Unix seconds, or a date with year and UTC
//! offset), otherwise a validated [`CivilDateTime`] for time normalization
//! to resolve. A severity becomes one of six ordered [`Severity`] levels.
//! A line without a match is flagged `Missing`; captured text that cannot be
//! read is flagged (`Invalid` with a [`TimestampError`], or `Unrecognized`)
//! with its span, never guessed at or dropped.
//!
//! [`find_level`] finds the level word of a raw line without a profile, for
//! colouring. It is careful rather than complete, so a line without a result
//! can still have a level; the timeline and the analytics use profiles.
//!
//! # Normalization
//!
//! A [`TimestampNormalizer`] places one source's timestamps on the UTC
//! timeline using the profile's [`SourceTimeZone`] (an IANA zone from
//! `jiff`'s bundled database, or a fixed offset): daylight-saving folds and
//! gaps are flagged in [`DstResolution`], and missing years are inferred
//! from a reference year and the order of events. Windows zone names are
//! mapped to IANA with the CLDR `windowsZones.xml` table (Unicode-3.0,
//! `LICENSE-UNICODE`; ADR 0004).
//!
//! # Records
//!
//! [`group_records`] groups a source's physical lines (from
//! `logsy_index::LineStream`) into logical records by the profile's
//! [`RecordBoundary`], keeping each record's full byte span and line range
//! as a `logsy_model::EventRef`, so a stack trace stays with its head line
//! byte for byte. Grouping keeps spans and line numbers, not text.
//!
//! # Fields
//!
//! [`FieldRule::extract`] reads a named field from an event's text, typed
//! as a [`FieldValue`] and flagged when missing or invalid.
//! [`read_events`] reads one source's records and hands each one's decoded
//! text over as an [`EventText`], for field search and metric extraction.
//! [`search_field`] finds a field name across sources of different formats
//! with a `logsy_search::Query`, reporting [`FieldHit`]s with the value's
//! original bytes and a [`FieldSourceReport`] for every source.
//!
//! # Timeline
//!
//! [`ChronologicalMerge`] merges several sources' [`TimedEvent`]s into one
//! timeline with stable tie-breaks, silent re-sorting within a
//! [`ReorderWindow`], late events flagged [`Placement::OutOfOrder`] and
//! never dropped, and memory bounded by [`MergeConfig`].
//!
//! [`build_timeline`] reads several sources side by side, places
//! their events with an [`EventClock`] each, merges them and applies a
//! [`TimelineFilter`]. The resulting [`Timeline`] holds references to the
//! events, never text, at most [`TimelineCap`] of them, and counts what is
//! hidden and what has no time. [`Timeline::nearest`] finds the event nearest
//! to a time in each source.
//!
//! [`FrozenSources`] fixes sources at the length they have, so that
//! a chart and the records behind it are read from the same bytes, and tells
//! which of them changed since.
//!
//! # Preview
//!
//! [`preview_profile`] shows what a profile, also an unsaved text,
//! makes of a source's first records or of a chosen part: every value with
//! its source bytes, every error, and totals. It runs the code of the real
//! run.
//!
//! This crate depends on `logsy-model`, `logsy-io`, `logsy-index`,
//! `logsy-search` (for its regex compilation and
//! limits), `logsy-document` (strict, versioned TOML), `regex` and `jiff`
//! (zone rules only), and on no UI framework.

mod builtin_profile;
mod capture_error;
mod capture_pattern;
mod chronological_merge;
mod civil_date_time;
mod event_clock;
mod event_reader;
mod event_reading;
mod field_extraction;
mod field_name;
mod field_rule;
mod field_search;
mod field_type;
mod field_value;
mod format_error;
mod frozen_sources;
mod level_in_line;
mod level_search_limit;
mod logical_record;
mod merge_config;
mod merged_event;
mod nearest_event;
mod normalization_error;
mod normalized_timestamp;
mod parsed_timestamp;
mod parser_profile;
mod placing_needs;
mod preview;
mod preview_error;
mod preview_limit;
mod preview_profile;
mod profile_error;
mod profile_form;
mod profile_limits;
mod profile_mapping;
mod record_boundary;
mod record_grouper;
mod record_grouping;
mod severity;
mod severity_extraction;
mod severity_filter;
mod severity_rule;
mod source_time_zone;
mod time_range;
mod time_zone_error;
mod timed_source;
mod timeline;
mod timeline_builder;
mod timeline_config;
mod timeline_entry;
mod timeline_error;
mod timeline_filter;
mod timeline_source;
mod timestamp_error;
mod timestamp_extraction;
mod timestamp_format;
mod timestamp_normalizer;
mod timestamp_reading;
mod timestamp_rule;
mod unit;
mod utc_offset;
mod utc_timestamp;
mod windows_zone_names;
mod year_inference;

pub use builtin_profile::BuiltinProfile;
pub use capture_error::CaptureError;
pub use capture_pattern::CapturePattern;
pub use chronological_merge::ChronologicalMerge;
pub use civil_date_time::CivilDateTime;
pub use event_clock::{EventClock, Untimed, UntimedCounts};
pub use event_reading::{EventReadError, EventText, read_events};
pub use field_extraction::FieldExtraction;
pub use field_name::is_valid_field_name;
pub use field_rule::FieldRule;
pub use field_search::{
    FieldHit, FieldSearchCounts, FieldSearchError, FieldSource, FieldSourceOutcome,
    FieldSourceReport, search_field,
};
pub use field_type::FieldType;
pub use field_value::FieldValue;
pub use format_error::FormatError;
pub use frozen_sources::{FrozenSources, SourceChange};
pub use level_in_line::{LevelInLine, find_level};
pub use level_search_limit::{
    DEFAULT_LEVEL_SEARCH_CHARS, InvalidLevelSearchLimit, LevelSearchLimit, MAX_LEVEL_SEARCH_CHARS,
};
pub use logical_record::LogicalRecord;
/// Where in a profile's text a problem is.
pub use logsy_document::TextLocation;
/// Search's regex limits, pattern errors, line-reading configuration and
/// queries, which profiles, event reading, field search and analytics use
/// too, re-exported so callers can name them without depending on
/// `logsy-search`.
pub use logsy_search::{PatternError, Query, RegexLimits, SearchConfig, grouped_digits};
pub use merge_config::{
    DEFAULT_MAX_BUFFERED_EVENTS, DEFAULT_REORDER_WINDOW, MAX_BUFFERED_EVENTS_CEILING,
    MAX_REORDER_WINDOW, MergeConfig, MergeConfigError, ReorderWindow,
};
pub use merged_event::{Mergeable, MergedEvent, Placement, TimedEvent};
pub use nearest_event::{Nearest, NearestInSource};
pub use normalization_error::NormalizationError;
pub use normalized_timestamp::{DstResolution, NormalizedTimestamp};
pub use parsed_timestamp::ParsedTimestamp;
pub use parser_profile::{PROFILE_SCHEMA_VERSION, ParserProfile};
pub use placing_needs::PlacingNeeds;
pub use preview::{
    FieldTotals, MAX_PREVIEW_TEXT_LEN, PreviewRecord, PreviewTotals, PreviewValue, Previewed,
    PreviewedTimestampError, ProfilePreview, SeverityTotals, TimestampTotals,
};
pub use preview_error::PreviewError;
pub use preview_limit::{DEFAULT_PREVIEW_RECORDS, MAX_PREVIEW_RECORDS, PreviewLimit};
pub use preview_profile::{PreviewInput, PreviewOutcome, PreviewRange, preview_profile};
pub use profile_error::{ProfileError, ProfileErrorKind};
pub use profile_form::{FieldForm, ProfileForm, copy_profile_text};
pub use profile_limits::{
    DEFAULT_MAX_PROFILE_FIELDS, DEFAULT_MAX_PROFILE_LEN, MAX_PROFILE_FIELDS_CEILING,
    MAX_PROFILE_LEN_CEILING, ProfileLimits, ProfileLimitsError,
};
pub use record_boundary::RecordBoundary;
pub use record_grouping::{GroupingError, GroupingOutcome, group_records};
pub use severity::Severity;
pub use severity_extraction::SeverityExtraction;
pub use severity_filter::SeverityFilter;
pub use severity_rule::SeverityRule;
pub use source_time_zone::SourceTimeZone;
pub use time_range::TimeRange;
pub use time_zone_error::TimeZoneError;
pub use timed_source::TimedSource;
pub use timeline::{HiddenCounts, Timeline, TimelineCounts, TimelineNotice};
pub use timeline_builder::{TimelineOutcome, TimelineProgress, build_timeline};
pub use timeline_config::{
    DEFAULT_TIMELINE_CAP, MAX_TIMELINE_CAP, MAX_TIMELINE_SOURCES, TimelineCap, TimelineConfig,
};
pub use timeline_entry::{StaleEntry, TimelineEntry};
pub use timeline_error::TimelineError;
pub use timeline_filter::TimelineFilter;
pub use timeline_source::{SourceReadOutcome, TimelineInput, TimelineSourceReport};
pub use timestamp_error::TimestampError;
pub use timestamp_extraction::TimestampExtraction;
pub use timestamp_format::TimestampFormat;
pub use timestamp_normalizer::TimestampNormalizer;
pub use timestamp_rule::TimestampRule;
pub use unit::Unit;
pub use utc_offset::UtcOffset;
pub use utc_timestamp::UtcTimestamp;
