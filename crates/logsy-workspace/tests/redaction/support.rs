//! Shared helpers: a source, rules, previewing and exporting.

use std::fmt::Display;
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use logsy_io::{EncodingChoice, PositionedReader, ReadLimits, detect_source_encoding};
use logsy_model::{
    ByteOffset, ByteSpan, CancellationToken, EventRef, FileGeneration, LineRange, Provenance,
    SourceId,
};
use logsy_search::{LiteralPattern, RegexLimits, RegexPattern, SearchConfig};
use logsy_workspace::{
    EvidenceContent, EvidenceSource, ExportError, ExportOutcome, PatternDisclosure, PatternSpec,
    PreviewOutcome, RedactionRule, RedactionRules, export_evidence, preview_redaction,
};

pub fn must<T, E: Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

/// A source file in its own folder, removed when dropped.
pub struct Source {
    pub folder: PathBuf,
    pub path: PathBuf,
    pub reader: PositionedReader,
}

impl Source {
    pub fn new(bytes: &[u8]) -> Self {
        Self::with_limits(bytes, ReadLimits::default())
    }

    pub fn with_limits(bytes: &[u8], limits: ReadLimits) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "logsy-workspace-redaction-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        must(fs::create_dir(&folder));
        let path = folder.join("app.log");
        must(fs::write(&path, bytes));
        let reader = must(PositionedReader::open(&path, limits));
        Self {
            folder,
            path,
            reader,
        }
    }

    pub fn evidence(&self) -> EvidenceSource<'_> {
        EvidenceSource {
            reader: &self.reader,
            encoding: must(detect_source_encoding(&self.reader, EncodingChoice::Detect)),
            source: SourceId::from_raw(1),
            generation: FileGeneration::FIRST,
        }
    }

    /// Exports `records` redacted into `folder/export`.
    pub fn export(
        &self,
        records: &[EventRef],
        rules: &RedactionRules,
    ) -> Result<ExportOutcome, ExportError> {
        export_evidence(
            &self.folder.join("export"),
            &[self.evidence()],
            records,
            EvidenceContent::Redacted(rules),
            &CancellationToken::new(),
        )
    }

    pub fn exported(&self, name: &str) -> Vec<u8> {
        must(fs::read(self.folder.join("export").join(name)))
    }

    pub fn manifest(&self) -> String {
        must(String::from_utf8(self.exported("manifest.jsonl")))
    }

    /// Every redaction the preview lists, as (record, line, start, end,
    /// rules).
    pub fn preview(
        &self,
        records: &[EventRef],
        rules: &RedactionRules,
    ) -> Vec<(usize, u64, u64, u64, Vec<usize>)> {
        let mut listed = Vec::new();
        let outcome = must(preview_redaction(
            &[self.evidence()],
            records,
            rules,
            &CancellationToken::new(),
            |found| {
                listed.push((
                    found.record,
                    found.line,
                    found.span.start().get(),
                    found.span.end().get(),
                    found.rules.clone(),
                ));
                ControlFlow::Continue(())
            },
        ));
        assert_eq!(
            outcome,
            PreviewOutcome::Completed {
                redactions: listed.len() as u64
            }
        );
        listed
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The record of `count` lines from line `first`, in the bytes `start..end`.
pub fn record(start: usize, end: usize, first: u64, count: u64) -> EventRef {
    let offset = |at: usize| ByteOffset::new(at as u64);
    EventRef::new(
        Provenance::new(
            SourceId::from_raw(1),
            FileGeneration::FIRST,
            must(ByteSpan::new(offset(start), offset(end))),
        ),
        must(LineRange::new(first, count)),
    )
}

/// Where `needle` is in `text`, as byte offsets.
pub fn find(text: &str, needle: &str) -> (u64, u64) {
    let start = must(text.find(needle).ok_or("needle"));
    (start as u64, (start + needle.len()) as u64)
}

pub fn literal(text: &str, replacement: &str) -> RedactionRule {
    RedactionRule {
        name: format!("rule <{}>", replacement.escape_debug()),
        pattern: PatternSpec::Literal(LiteralPattern {
            text: text.to_owned(),
            ..LiteralPattern::default()
        }),
        replacement: replacement.to_owned(),
        disclosure: PatternDisclosure::Withhold,
    }
}

pub fn regex(pattern: &str, replacement: &str) -> RedactionRule {
    RedactionRule {
        name: format!("rule <{}>", replacement.escape_debug()),
        pattern: PatternSpec::Regex(RegexPattern {
            pattern: pattern.to_owned(),
            ..RegexPattern::default()
        }),
        replacement: replacement.to_owned(),
        disclosure: PatternDisclosure::Write,
    }
}

pub fn rules(rules: Vec<RedactionRule>) -> RedactionRules {
    with_config(rules, SearchConfig::default())
}

pub fn with_config(rules: Vec<RedactionRule>, config: SearchConfig) -> RedactionRules {
    must(RedactionRules::new(rules, &RegexLimits::default(), config))
}

/// Every file under `folder`, read whole.
pub fn all_bytes(folder: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    for entry in must(fs::read_dir(folder)) {
        bytes.extend(must(fs::read(must(entry).path())));
    }
    bytes
}

pub fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}
