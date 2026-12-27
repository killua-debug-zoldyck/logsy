//! What a preview of a redacted export found, and how far it is.

use std::sync::Arc;

use logsy_model::{ByteSpan, SourceId};
use logsy_workspace::RedactionRules;

use super::RedactionDraft;
use crate::Marked;

/// One span that a redacted export replaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewedSpan {
    /// The record's place among the exported ones, from 0.
    pub record: usize,
    /// The source of the record.
    pub source: SourceId,
    /// The 1-based physical line.
    pub line: u64,
    /// The source's bytes that are replaced.
    pub span: ByteSpan,
    /// The start of the source's text that is replaced, decoded; at most
    /// [`SHOWN_SPAN_BYTES`](super::SHOWN_SPAN_BYTES) of its bytes.
    pub found: String,
    /// Whether `found` is only the start of the span.
    pub is_cut: bool,
    /// What is written instead.
    pub replacement: String,
    /// The numbers of the rules that matched, from 1.
    pub rules: Vec<usize>,
}

/// How far a preview is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedactionStage {
    /// A task looks for the spans.
    Previewing,
    /// Every record was searched.
    Previewed {
        /// The first spans, in export order, at most
        /// [`MAX_PREVIEWED_SPANS`](super::MAX_PREVIEWED_SPANS).
        spans: Vec<PreviewedSpan>,
        /// Every span the export replaces.
        total: u64,
    },
    /// The user stopped it.
    Cancelled,
    /// The rules or a record cannot be used, for this reason.
    Failed(String),
}

/// The last preview: the rules and bookmarks it was made for, and what it
/// found.
#[derive(Clone, Debug)]
pub struct RedactionPreview {
    pub(crate) draft: RedactionDraft,
    pub(crate) marked: Vec<Marked>,
    pub(crate) stage: RedactionStage,
    /// The rules it compiled, which a redacted export of the same draft and
    /// bookmarks uses.
    pub(crate) rules: Option<Arc<RedactionRules>>,
}

impl RedactionPreview {
    /// The rules it was made for.
    pub fn draft(&self) -> &RedactionDraft {
        &self.draft
    }

    /// How far it is.
    pub fn stage(&self) -> &RedactionStage {
        &self.stage
    }
}
