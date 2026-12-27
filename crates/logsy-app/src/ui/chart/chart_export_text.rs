//! What a chart's export says in words: how far it is, and what its picture
//! shows. Paths go through `DisplayText`.

use std::ops::Range;

use super::chart_text::safe;
use crate::ui::number_text::grouped;
use crate::{ChartExportStage, ChartExportStatus};

/// How far the export is, in one sentence.
pub(in crate::ui) fn export_status(status: &ChartExportStatus) -> String {
    let path = safe(&status.destination().to_string_lossy());
    match status.stage() {
        ChartExportStage::Exporting => format!("Exporting to {path}…"),
        ChartExportStage::Exported { rows: 1 } => format!("Exported 1 row of numbers to {path}."),
        ChartExportStage::Exported { rows } => {
            format!("Exported {} rows of numbers to {path}.", grouped(*rows))
        }
        ChartExportStage::Cancelled => format!(
            "The export was cancelled. What it wrote in {path} is kept, not marked complete."
        ),
        ChartExportStage::Failed(why) => format!("The chart was not exported: {}.", safe(why)),
    }
}

/// What the picture shows of the buckets: those in view, of which
/// `exported` have their numbers in the export.
pub(in crate::ui) fn picture_buckets(in_view: Range<usize>, exported: Range<usize>) -> String {
    let count = |range: &Range<usize>| match range.len() {
        1 => "1 bucket".to_owned(),
        len => format!("{} buckets", grouped(len as u64)),
    };
    if in_view == exported {
        return format!("The picture shows the {} exported.", count(&exported));
    }
    format!(
        "The picture shows the {} in view; the numbers are those of the {} chosen, which it marks.",
        count(&in_view),
        count(&exported)
    )
}
