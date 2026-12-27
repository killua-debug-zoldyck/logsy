//! What the evidence dialog says in words: what an export takes, what a
//! preview found, and how far each is. Paths and reasons go through `DisplayText`.

use super::number_text::grouped;
use logsy_workspace::MANIFEST_FILE;

use crate::{
    DisplayText, EvidenceExportStatus, EvidencePick, EvidenceStage, PreviewedSpan, RedactionStage,
};

/// Characters of a path or a reason that are shown.
const SHOWN: usize = 4096;

fn safe(text: &str) -> String {
    DisplayText::new(text, 0, SHOWN).text().to_owned()
}

fn counted(count: u64, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{} {many}", grouped(count)),
    }
}

/// What an export takes now, in a sentence or two.
pub(super) fn pick_text(pick: EvidencePick) -> String {
    let taken = if pick.records == 0 {
        "No current bookmarks to export.".to_owned()
    } else {
        format!(
            "{} of {}.",
            counted(
                pick.records as u64,
                "bookmarked record",
                "bookmarked records"
            ),
            counted(pick.files as u64, "file", "files")
        )
    };
    match pick.left_out {
        0 => taken,
        1 => format!("{taken} 1 bookmark is left out: stale or unverified."),
        many => format!(
            "{taken} {} bookmarks are left out: stale or unverified.",
            grouped(many as u64)
        ),
    }
}

/// How far the export is.
pub(super) fn status_text(status: &EvidenceExportStatus) -> String {
    let folder = safe(&status.destination().to_string_lossy());
    let how = if status.choice().is_redacted() {
        "redacted"
    } else {
        "raw: not redacted"
    };
    match status.stage() {
        EvidenceStage::Exporting => format!("Exporting to {folder}…"),
        EvidenceStage::Exported {
            records,
            records_file,
            ..
        } => format!(
            "Exported {}, {how}. The records are in {}, their provenance in {MANIFEST_FILE} \
             beside them.",
            counted(*records, "record", "records"),
            safe(&records_file.to_string_lossy())
        ),
        EvidenceStage::Cancelled => format!(
            "The export was cancelled. Anything it wrote in {folder} is kept, not marked complete."
        ),
        EvidenceStage::Failed(why) => format!("Not exported: {}", safe(why)),
    }
}

/// What the last preview found, or why it is not there; `is_current` says
/// whether it is of the rules and bookmarks as they are now.
pub(super) fn preview_text(stage: &RedactionStage, is_current: bool) -> String {
    match stage {
        RedactionStage::Previewing => "Looking for what the rules replace…".to_owned(),
        RedactionStage::Previewed { .. } if !is_current => {
            "The rules or the bookmarks changed since the preview: preview again.".to_owned()
        }
        RedactionStage::Previewed { total: 0, .. } => {
            "The rules find nothing: these records would be exported as they are. Check the rules."
                .to_owned()
        }
        RedactionStage::Previewed { spans, total } => {
            let replaced = format!(
                "{} will be replaced. Nothing is written until you export.",
                counted(*total, "span", "spans")
            );
            if spans.len() as u64 == *total {
                replaced
            } else {
                format!(
                    "{replaced} The first {} are listed.",
                    grouped(spans.len() as u64)
                )
            }
        }
        RedactionStage::Cancelled => "The preview was cancelled.".to_owned(),
        RedactionStage::Failed(why) => format!("Not previewed: {}", safe(why)),
    }
}

/// One replaced span, with the name of its file.
pub(super) fn span_text(span: &PreviewedSpan, file: &str) -> String {
    let rules: Vec<String> = span.rules.iter().map(usize::to_string).collect();
    let rules = match rules.len() {
        1 => format!("rule {}", rules[0]),
        _ => format!("rules {}", rules.join(", ")),
    };
    let cut = if span.is_cut { "…" } else { "" };
    format!(
        "{}, record {}, line {}: «{}{cut}» → «{}», {rules}",
        safe(file),
        span.record + 1,
        grouped(span.line),
        safe(&span.found),
        safe(&span.replacement)
    )
}
