//! Investigation workspace for Logsy.
//!
//! # Evidence export
//!
//! [`export_evidence`] writes the selected raw records, byte for
//! byte, with their provenance (source, path, file generation, byte span and
//! line range) into a new folder, and never writes to a source or overwrites
//! anything. The format (a raw records file and a JSON Lines manifest ending
//! in a completion line) is described there and in ADR 0009.
//!
//! Whether the records are redacted is a required choice
//! ([`EvidenceContent`], ADR 0016). [`RedactionRules`] say what to
//! replace, [`preview_redaction`] lists the exact spans first, and a redacted
//! export replaces those and records them in its manifest.
//!
//! # Chart data
//!
//! [`export_chart_data`] (ADR 0015) writes the numbers behind a chart
//! as CSV into a new folder, with a second file that says how they were
//! aggregated and what they leave out, of all the buckets or of the chosen
//! ones, and optionally a picture of the chart with how it was drawn.
//!
//! # Workspace file
//!
//! A [`Workspace`] is one SQLite database of investigation metadata,
//! separate from the preferences in `settings.toml` (ADR 0012). Its
//! schema is versioned and migrated, a file that is missing, damaged, newer
//! or not a workspace is refused untouched, and every save is one
//! transaction. Today it stores named documents in Logsy's own formats
//! ([`DocumentKind`]) and the saved investigation below.
//!
//! # The saved investigation
//!
//! A [`SavedInvestigation`] (ADR 0021) is the open sources and tabs,
//! with their filters and places. [`Workspace::save_investigation`] replaces
//! it in one transaction, and [`Workspace::investigation`] reads it back
//! identical, after checking every size and value, because a workspace may
//! come from someone else. Neither touches the path of any source: look at
//! [`SavedInvestigation::paths`] first, which flags network paths, and open
//! what the user wants. Its [`SavedBookmark`]s (ADR 0022) mark lines and
//! events, with the user's notes and a digest of the marked bytes, never the
//! bytes.
//!
//! # Search profiles
//!
//! A [`SearchProfile`] (ADR 0013) is a reusable search: named include
//! and exclude patterns with their options, in a versioned text format
//! (`docs/how-it-works/file-formats.html`, "Search profiles"). It is
//! validated by compiling it exactly as a live query, exported to new files
//! only, imported from a file and saved in a workspace, all without any
//! network access.
//!
//! # Highlight rules
//!
//! [`HighlightRules`] (`docs/how-it-works/file-formats.html`, "Highlight
//! rules") are ordered patterns that make parts of a line stand out, each
//! with a [`HighlightStyle`]: a semantic name with a cue other than colour,
//! never a colour.
//! `logsy_search::Highlighter` finds the parts.
//!
//! # Chart configurations and parser profiles
//!
//! A [`ChartConfiguration`] (ADR 0014) is a metric definition with its
//! aggregation settings, in a versioned text format
//! (`docs/how-it-works/file-formats.html`, "Chart configurations"). It
//! restores to the identical definition or is refused; no setting is ever
//! filled in. A [`SavedParserProfile`] keeps a parser profile as the text it
//! was written in.
//!
//! This crate depends on `logsy-model`, `logsy-io` (to read records through
//! read-only readers), `logsy-index` (to redact line by line), `logsy-search`, `logsy-analytics` and `logsy-parser`
//! (to validate saved searches, charts and profiles), `logsy-document` (strict, versioned TOML) and `rusqlite` with bundled
//! SQLite, and on no UI framework.

mod chart_about;
mod chart_configuration;
mod chart_configuration_problem;
mod chart_export;
mod chart_format;
mod chart_rows;
mod csv_text;
mod definition_error;
mod document_file;
mod document_kind;
mod document_name;
mod evidence_export;
mod evidence_manifest;
mod evidence_source;
mod export_error;
mod highlight_rules;
mod highlight_rules_format;
mod highlight_rules_problem;
mod highlight_style;
mod investigation;
mod json_text;
mod new_file;
mod pattern_format;
mod pattern_spec;
mod record_redaction;
mod redaction_preview;
mod redaction_rules;
mod replacement_text;
mod saved_documents;
mod saved_parser_profile;
mod search_profile;
mod search_profile_format;
mod search_profile_problem;
mod workspace;
mod workspace_error;
mod workspace_schema;

pub use chart_configuration::{
    CHART_CONFIGURATION_SCHEMA_VERSION, ChartAggregation, ChartConfiguration,
    ChartConfigurationError, MAX_CHART_CONFIGURATION_LEN, MAX_CHART_QUANTILES,
    export_chart_configuration, import_chart_configuration,
};
pub use chart_configuration_problem::ChartConfigurationProblem;
pub use chart_export::{
    ChartData, ChartExport, ChartPicture, ChartSource, SourceCoverage, export_chart_data,
    export_charts,
};
pub use definition_error::DefinitionError;
pub use document_file::DocumentFileError;
pub use document_kind::DocumentKind;
pub use document_name::MAX_DOCUMENT_NAME_CHARS;
pub use evidence_export::{EvidenceContent, ExportOutcome, ExportSummary, export_evidence};
pub use evidence_manifest::MANIFEST_FILE;
pub use evidence_source::EvidenceSource;
pub use export_error::ExportError;
pub use highlight_rules::{
    HIGHLIGHT_RULES_SCHEMA_VERSION, HighlightRule, HighlightRules, HighlightRulesError,
    MAX_HIGHLIGHT_RULES_LEN, export_highlight_rules, import_highlight_rules,
};
pub use highlight_rules_problem::HighlightRulesProblem;
pub use highlight_style::{HighlightCue, HighlightStyle};
pub use investigation::{
    MAX_ANNOTATION_LEN, MAX_SAVED_BOOKMARKS, MAX_SAVED_LABEL_LEN, MAX_SAVED_PATH_LEN,
    MAX_SAVED_SOURCES, MAX_SAVED_TABS, MAX_SAVED_TEXT_LEN, SavedBookmark, SavedInvestigation,
    SavedMark, SavedPause, SavedPosition, SavedSelection, SavedSource, SavedSourceView, SavedTab,
    SavedTimelineView,
};
pub use pattern_spec::PatternSpec;
pub use record_redaction::Redaction;
pub use redaction_preview::{PreviewOutcome, preview_redaction};
pub use redaction_rules::{
    PatternDisclosure, RedactionError, RedactionProblem, RedactionRule, RedactionRules,
};
pub use saved_documents::{IfPresent, MAX_DOCUMENT_LEN};
pub use saved_parser_profile::{
    ParserProfileError, SavedParserProfile, export_parser_profile, import_parser_profile,
};
pub use search_profile::{
    MAX_SEARCH_PROFILE_LEN, SEARCH_PROFILE_SCHEMA_VERSION, SearchProfile, SearchProfileError,
    export_search_profile, import_search_profile,
};
pub use search_profile_problem::SearchProfileProblem;
pub use workspace::Workspace;
pub use workspace_error::WorkspaceError;
pub use workspace_schema::WORKSPACE_SCHEMA_VERSION;
