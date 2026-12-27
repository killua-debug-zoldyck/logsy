//! A preview of a redacted export, taken on the UI thread and run in a
//! task: it compiles the rules and lists what the export would replace.

use std::ops::ControlFlow;
use std::sync::Arc;

use logsy_io::decode;
use logsy_model::{ByteOffset, ByteSpan, CancellationToken, EventRef};
use logsy_search::{RegexLimits, SearchConfig};
use logsy_workspace::{
    PreviewOutcome, Redaction, RedactionRule, RedactionRules, preview_redaction,
};

use super::{EvidenceRecords, PreviewedSpan, RedactionStage};

/// Most spans a preview keeps to show; it counts all of them. One screen
/// shows a few dozen. **Provisional**: the maintainer must confirm it.
pub const MAX_PREVIEWED_SPANS: usize = 1_000;

/// Most bytes of a span that a preview shows. Even, so that a span of
/// UTF-16 is cut between code units.
pub const SHOWN_SPAN_BYTES: u64 = 256;

/// A preview of the redaction of bookmarks.
pub(crate) struct PreviewJob {
    pub(crate) records: EvidenceRecords,
    pub(crate) rules: Vec<RedactionRule>,
    pub(crate) limits: RegexLimits,
    pub(crate) config: SearchConfig,
}

/// What a preview found, with the rules it compiled.
pub(crate) struct PreviewAnswer {
    pub(crate) rules: Arc<RedactionRules>,
    pub(crate) stage: RedactionStage,
}

impl PreviewJob {
    /// Compiles the rules, finds the records and lists the spans to replace,
    /// by the same code as the export. Writes nothing.
    ///
    /// # Errors
    ///
    /// Says why the rules cannot be used, a record cannot be found, or the
    /// export would stop, such as at a line too long to search completely.
    pub(crate) fn run(&self, cancel: &CancellationToken) -> Result<PreviewAnswer, String> {
        let rules = RedactionRules::new(self.rules.clone(), &self.limits, self.config)
            .map_err(|error| error.to_string())?;
        let rules = Arc::new(rules);
        let Some(records) = self.records.find(cancel)? else {
            return Ok(PreviewAnswer {
                rules,
                stage: RedactionStage::Cancelled,
            });
        };
        let sources = self.records.evidence_sources();
        let mut spans = Vec::new();
        let outcome = preview_redaction(&sources, &records, &rules, cancel, |redaction| {
            if spans.len() < MAX_PREVIEWED_SPANS {
                spans.push(self.shown(&records, redaction));
            }
            ControlFlow::Continue(())
        });
        let stage = match outcome.map_err(|error| error.to_string())? {
            PreviewOutcome::Completed { redactions } => RedactionStage::Previewed {
                spans,
                total: redactions,
            },
            PreviewOutcome::Stopped { .. } | PreviewOutcome::Cancelled { .. } => {
                RedactionStage::Cancelled
            }
        };
        Ok(PreviewAnswer { rules, stage })
    }

    /// `redaction` as the dialog lists it, with the start of the text that
    /// it replaces.
    fn shown(&self, records: &[EventRef], redaction: &Redaction<'_>) -> PreviewedSpan {
        // The engine's record indexes are those of `records`.
        let source = records[redaction.record].provenance().source();
        let span = redaction.span;
        let is_cut = span.len() > SHOWN_SPAN_BYTES;
        let end = span.start().get() + span.len().min(SHOWN_SPAN_BYTES);
        let found = self
            .records
            .sources
            .iter()
            .find(|one| one.source == source)
            .and_then(|one| {
                let shown = ByteSpan::new(span.start(), ByteOffset::new(end)).ok()?;
                let mut bytes = Vec::new();
                one.reader.read_span(shown, &mut bytes).ok()?;
                let text = decode(one.encoding.encoding, &bytes, span.start());
                Some(text.text().to_owned())
            });
        PreviewedSpan {
            record: redaction.record,
            source,
            line: redaction.line,
            span,
            found: found.unwrap_or_else(|| "(its text could not be read again)".to_owned()),
            is_cut,
            replacement: redaction.replacement.to_owned(),
            rules: redaction.rules.iter().map(|rule| rule + 1).collect(),
        }
    }
}
