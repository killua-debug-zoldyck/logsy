use eframe::egui::Ui;
use eframe::egui::accesskit::Live;

use crate::FolderReport;

/// Most skipped entries that a notice names; it counts the rest.
const NAMED: usize = 5;

/// Messages that stay until the user closes them.
#[derive(Default)]
pub(super) struct Notices {
    texts: Vec<String>,
    /// The text about a folder of which something was left out.
    about_skipped: Option<String>,
}

/// What the user does with the messages, besides closing them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct NoticesDone {
    /// Show everything that was left out of folders.
    pub(super) shows_skipped: bool,
}

/// Most messages at once; older ones make room.
const MOST: usize = 5;

impl Notices {
    pub(super) fn add(&mut self, text: String) {
        if self.texts.contains(&text) {
            return;
        }
        if self.texts.len() == MOST {
            self.texts.remove(0);
        }
        self.texts.push(text);
    }

    /// Says what happened to a folder, unless every file simply opened.
    pub(super) fn add_folder(&mut self, report: &FolderReport) {
        if let Some(text) = folder_text(report) {
            if !report.skipped.is_empty() {
                self.about_skipped = Some(text.clone());
            }
            self.add(text);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    pub(super) fn draw(&mut self, ui: &mut Ui) -> NoticesDone {
        let mut done = NoticesDone::default();
        // Screen readers say what is added here.
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |node| node.set_live(Live::Polite));
        let mut closed = None;
        for (index, text) in self.texts.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Dismiss").clicked() {
                    closed = Some(index);
                }
                // One button is enough: the list has every folder.
                if self.about_skipped.as_ref() == Some(text) {
                    done.shows_skipped = ui.small_button("Show skipped files").clicked();
                }
                ui.label(text);
            });
        }
        if let Some(closed) = closed {
            self.texts.remove(closed);
        }
        done
    }
}

fn folder_text(report: &FolderReport) -> Option<String> {
    if report.skipped.is_empty() && report.no_room == 0 && report.over_limit == 0 {
        return None;
    }
    let mut text = format!(
        "{}: {} files opened.",
        report.folder.display(),
        report.opened
    );
    if report.over_limit > 0 {
        text.push_str(&format!(
            " {} more were not opened, because of the limit that you chose.",
            report.over_limit
        ));
    }
    if report.no_room > 0 {
        text.push_str(&format!(
            " {} more were not opened, because no more tabs are allowed.",
            report.no_room
        ));
    }
    if !report.skipped.is_empty() {
        text.push_str(&format!(" {} entries were skipped:", report.skipped.len()));
        for skipped in report.skipped.iter().take(NAMED) {
            text.push_str(&format!("\n{skipped}"));
        }
        if report.skipped.len() > NAMED {
            text.push_str(&format!("\nand {} more", report.skipped.len() - NAMED));
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use logsy_platform::SkipReason;

    use super::*;
    use crate::{SkipCause, SkippedSource};

    fn report(skipped: usize, no_room: u64) -> FolderReport {
        FolderReport {
            folder: PathBuf::from(r"C:\logs"),
            opened: 2,
            already_open: 1,
            skipped: (0..skipped)
                .map(|n| SkippedSource {
                    path: PathBuf::from(format!(r"C:\logs\link{n}")),
                    cause: SkipCause::Walk(SkipReason::ReparsePoint),
                })
                .collect(),
            over_limit: 0,
            no_room,
        }
    }

    #[test]
    fn a_folder_that_opened_completely_needs_no_notice() {
        assert_eq!(folder_text(&report(0, 0)), None);
    }

    #[test]
    fn everything_left_out_is_named_or_counted() {
        let text = folder_text(&report(7, 12)).unwrap_or_default();
        for expected in [
            r"C:\logs",
            "2 files opened",
            "12 more",
            "7 entries",
            "link0",
            "link4",
            "2 more",
        ] {
            assert!(text.contains(expected), "{expected} not in {text}");
        }
        assert!(!text.contains("link5"));
    }

    #[test]
    fn the_chosen_limit_is_told_from_missing_room() {
        let report = FolderReport {
            over_limit: 8,
            ..report(0, 0)
        };
        let text = folder_text(&report).unwrap_or_default();
        assert!(text.contains("8 more") && text.contains("limit that you chose"));
        assert!(!text.contains("tabs"), "{text}");
    }

    #[test]
    fn notices_are_bounded_and_not_repeated() {
        let mut notices = Notices::default();
        for number in [0, 0, 1, 2, 3, 4, 5, 6, 6] {
            notices.add(number.to_string());
        }
        assert_eq!(notices.texts, ["2", "3", "4", "5", "6"]);
    }
}
