use eframe::egui::Ui;
use eframe::egui::accesskit::Live;
use logsy_io::SourceEncoding;

use super::number_text::{grouped, size};
use crate::{OpenView, Selection, SourceNow};

/// Draws what is known of the source that is shown.
///
/// `copied` is the last copy: what was selected then, and what to say about it.
/// `said` is a message about the last thing done.
pub(super) fn draw_status(
    ui: &mut Ui,
    view: Option<&OpenView<'_>>,
    copied: Option<&(Selection, String)>,
    said: Option<&str>,
) {
    ui.horizontal(|ui| {
        if let Some(said) = said {
            let label = ui.label(said);
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
            ui.separator();
        }
        let Some(view) = view else {
            ui.weak("Logsy opens files read-only");
            return;
        };
        if let Some(problem) = view.problem {
            ui.label(format!("Cannot read further: {problem}"));
            ui.separator();
        }
        for part in [
            encoding(view.now),
            size(view.now.source_len),
            lines(
                view.now.line_count,
                view.now.indexed_bytes,
                view.now.source_len,
            ),
            "read-only".to_owned(),
        ] {
            ui.weak(part);
            ui.separator();
        }
        if let Some(selection) = view.selection().filter(|selection| !selection.is_empty()) {
            if selection.generation() != view.now.index.generation() {
                ui.label("Stale selection from an earlier file generation");
                return;
            }
            let bytes = selection.end().get() - selection.start().get();
            ui.label(match copied {
                Some((copied, text)) if *copied == selection => text.clone(),
                _ => format!("{} selected", size(bytes)),
            });
        }
    });
}

fn encoding(now: &SourceNow) -> String {
    let encoding = now.index.index(now.index.generation());
    let Ok(encoding) = encoding.map(|index| index.encoding()) else {
        return "unknown encoding".to_owned();
    };
    let name = match encoding.encoding {
        SourceEncoding::Utf8 => "UTF-8",
        SourceEncoding::Utf16Le => "UTF-16 LE",
        SourceEncoding::Utf16Be => "UTF-16 BE",
    };
    if encoding.has_bom {
        format!("{name} with BOM")
    } else {
        name.to_owned()
    }
}

/// How many lines there are, or how far the index is.
pub(super) fn lines(line_count: u64, indexed_bytes: u64, source_len: u64) -> String {
    let count = grouped(line_count);
    if indexed_bytes >= source_len {
        let noun = if line_count == 1 { "line" } else { "lines" };
        return format!("{count} {noun}");
    }
    // In 128 bits, because a hundred times the bytes may not fit into 64.
    let percent = u128::from(indexed_bytes) * 100 / u128::from(source_len.max(1));
    format!("{count} lines so far, {percent}% indexed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_of_lines_is_final_only_when_everything_is_indexed() {
        assert_eq!(lines(0, 0, 0), "0 lines");
        assert_eq!(lines(1, 5, 5), "1 line");
        assert_eq!(lines(6_413_472, 9, 9), "6,413,472 lines");
        assert_eq!(lines(1_234, 999, 2_000), "1,234 lines so far, 49% indexed");
        assert_eq!(
            lines(7, u64::MAX - 1, u64::MAX),
            "7 lines so far, 99% indexed"
        );
    }
}
