use std::ops::Range;
use std::path::Path;

use logsy_model::EventRef;
use logsy_search::CaseSensitivity;

use crate::json_text::push_json_string;
use crate::{
    EvidenceContent, ExportSummary, PatternDisclosure, PatternSpec, Redaction, RedactionRule,
};

/// The manifest's format name, in its first line.
const FORMAT: &str = "logsy-evidence";
/// The manifest format version. Version 2 says whether records are redacted.
const VERSION: u32 = 2;
/// The name of the manifest file in the folder of an evidence export.
pub const MANIFEST_FILE: &str = "manifest.jsonl";

/// Where a record ended up, and how.
pub(crate) struct Exported {
    /// Its bytes in the records file.
    pub(crate) span: Range<u64>,
    /// The spans replaced in it, for a redacted export.
    pub(crate) redactions: Option<u64>,
}

/// The manifest's first line.
pub(crate) fn header(content: &EvidenceContent<'_>) -> String {
    let redacted = matches!(content, EvidenceContent::Redacted(_));
    let mut line = String::from("{\"format\":");
    push_json_string(&mut line, FORMAT);
    line.push_str(&format!(
        ",\"version\":{VERSION},\"redacted\":{redacted},\"records_file\":"
    ));
    push_json_string(&mut line, content.records_file());
    line.push_str("}\n");
    line
}

/// One redaction rule. Its pattern is written only if the rule says so,
/// because a pattern can be the very secret it removes.
pub(crate) fn rule_line(index: usize, rule: &RedactionRule) -> String {
    let mut line = format!("{{\"rule\":{index},\"name\":");
    push_json_string(&mut line, &rule.name);
    let (case, text) = match &rule.pattern {
        PatternSpec::Literal(literal) => (literal.case, &literal.text),
        PatternSpec::Regex(regex) => (regex.case, &regex.pattern),
    };
    line.push_str(&format!(
        ",\"kind\":\"{}\",\"ignore_case\":{}",
        rule.pattern.key(),
        case == CaseSensitivity::Insensitive
    ));
    if let PatternSpec::Literal(literal) = &rule.pattern {
        line.push_str(&format!(",\"whole_word\":{}", literal.whole_word));
    }
    line.push_str(",\"replacement\":");
    push_json_string(&mut line, &rule.replacement);
    match rule.disclosure {
        PatternDisclosure::Write => {
            line.push_str(",\"pattern\":");
            push_json_string(&mut line, text);
        }
        PatternDisclosure::Withhold => line.push_str(",\"pattern_withheld\":true"),
    }
    line.push_str("}\n");
    line
}

/// One replaced span: where it was in the source and where its replacement
/// is in the records file. It comes before its record's line.
pub(crate) fn redaction_line(redaction: &Redaction<'_>, exported: Range<u64>) -> String {
    let rules: Vec<_> = redaction.rules.iter().map(usize::to_string).collect();
    format!(
        "{{\"redaction_in_record\":{},\"line\":{},\"span\":{{\"start\":{},\"end\":{}}},\"rules\":[{}],\"export_span\":{{\"start\":{},\"end\":{}}}}}\n",
        redaction.record,
        redaction.line,
        redaction.span.start().get(),
        redaction.span.end().get(),
        rules.join(","),
        exported.start,
        exported.end
    )
}

/// One record's line: its provenance (source, path, generation, span,
/// lines), whether it is still byte for byte the original (in a redacted
/// export), and where it is in the records file. A path that is not valid
/// Unicode is written lossily and flagged `"path_lossy":true`.
pub(crate) fn record_line(
    index: usize,
    event: EventRef,
    path: &Path,
    exported: &Exported,
) -> String {
    let provenance = event.provenance();
    let (span, lines) = (event.span(), event.lines());
    let mut line = format!(
        "{{\"record\":{index},\"source\":{},\"path\":",
        provenance.source().get()
    );
    match path.to_str() {
        Some(text) => push_json_string(&mut line, text),
        None => {
            push_json_string(&mut line, &path.to_string_lossy());
            line.push_str(",\"path_lossy\":true");
        }
    }
    line.push_str(&format!(
        ",\"generation\":{},\"span\":{{\"start\":{},\"end\":{}}},\"lines\":{{\"first\":{},\"count\":{}}}",
        provenance.generation().get(),
        span.start().get(),
        span.end().get(),
        lines.first(),
        lines.count(),
    ));
    if let Some(redactions) = exported.redactions {
        line.push_str(&format!(
            ",\"redactions\":{redactions},\"byte_exact\":{}",
            redactions == 0
        ));
    }
    line.push_str(&format!(
        ",\"export_span\":{{\"start\":{},\"end\":{}}}}}\n",
        exported.span.start, exported.span.end
    ));
    line
}

/// The manifest's last line, written only once every record and byte is
/// on disk: an export without it is incomplete.
pub(crate) fn trailer(summary: &ExportSummary, content: &EvidenceContent<'_>) -> String {
    let redactions = match content {
        EvidenceContent::UnredactedRaw => String::new(),
        EvidenceContent::Redacted(_) => format!(",\"redactions\":{}", summary.redactions),
    };
    format!(
        "{{\"complete\":true,\"records\":{},\"bytes\":{}{redactions}}}\n",
        summary.records, summary.bytes
    )
}

// Unpaired surrogates in file names exist only on Windows, Logsy's platform.
#[cfg(all(test, windows))]
mod tests {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use logsy_model::{
        ByteOffset, ByteSpan, EventRef, FileGeneration, LineRange, Provenance, SourceId,
    };

    use super::{Exported, record_line};

    #[test]
    fn a_path_that_is_not_unicode_is_written_lossily_and_flagged() {
        // An unpaired surrogate is a valid Windows file name but not Unicode.
        let path = PathBuf::from(OsString::from_wide(&[0x61, 0xD800, 0x62]));
        let span = ByteSpan::new(ByteOffset::new(0), ByteOffset::new(1)).expect("span");
        let event = EventRef::new(
            Provenance::new(SourceId::from_raw(1), FileGeneration::FIRST, span),
            LineRange::new(1, 1).expect("lines"),
        );
        let line = record_line(
            0,
            event,
            &path,
            &Exported {
                span: 0..1,
                redactions: None,
            },
        );
        assert!(
            line.contains("\"path\":\"a\u{FFFD}b\",\"path_lossy\":true"),
            "{line}"
        );
    }
}
