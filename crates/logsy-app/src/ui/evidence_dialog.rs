//! The dialog that exports the bookmarked records as evidence. What
//! leaves Logsy is chosen for every export: nothing is chosen
//! when it opens, and nothing after an export. A redacted export needs a
//! current preview of its rules.

use std::path::PathBuf;

use eframe::egui::accesskit::Live;
use eframe::egui::{Button, ScrollArea, Ui};
use logsy_search::MAX_QUERY_PATTERNS;

use super::dialog::{DialogFrame, show_titled};
use super::evidence_text::{pick_text, status_text};
use super::focus_mark::{follow_focus, mark_focus};
use super::path_field::{PathField, PathPurpose};
use super::redaction_preview_view::{PreviewAsked, draw_preview};
use super::redaction_rule_row::draw_redaction_rule;
use super::{Palette, sizes};
use crate::ui::check_marks::radio;
use crate::{EvidenceChoice, EvidenceStage, RedactionDraft, RedactionStage, Workbench};

/// The dialog's name, which screen readers say, and its heading.
const NAME: &str = "Export evidence";

const RAW: &str = "Raw: exactly as logged, secrets included";
const REDACTED: &str = "Redacted: every match of the rules replaced";

const FOLDER: PathPurpose = PathPurpose {
    id: "folder to export evidence to",
    hint: "New folder for the evidence",
    name: "New folder to export the evidence to",
    button: "Export",
};

/// What the user chose to leave Logsy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Raw,
    Redacted,
}

/// Exports the current bookmarks into a new folder.
pub(super) struct EvidenceDialog {
    is_open: bool,
    path: PathField,
    /// What leaves Logsy with the next export; `None` until the user says.
    choice: Option<Kind>,
    /// The redaction rules, kept while the window is open.
    draft: RedactionDraft,
    /// Whether an export was asked for since the dialog opened, so that what
    /// it says is about this one.
    asked: bool,
    takes_focus: bool,
    /// The rule whose pattern takes the keyboard in the next frame.
    rule_focus: Option<usize>,
    /// Whether what the preview asked for finds is to be scrolled into view
    /// once it ends.
    reveals_preview: bool,
}

impl Default for EvidenceDialog {
    fn default() -> Self {
        Self {
            is_open: false,
            path: PathField::new(&FOLDER),
            choice: None,
            draft: RedactionDraft::default(),
            asked: false,
            takes_focus: false,
            rule_focus: None,
            reveals_preview: false,
        }
    }
}

/// What the user asked of the dialog.
#[derive(Default)]
struct Asked {
    export: Option<PathBuf>,
    preview: PreviewAsked,
    cancels: bool,
    closes: bool,
}

impl EvidenceDialog {
    /// Opens it with nothing chosen, and with the rules of the last time or
    /// one new rule.
    pub(super) fn open(&mut self) {
        let mut draft = std::mem::take(&mut self.draft);
        if draft.rules.is_empty() {
            draft.add();
        }
        *self = Self {
            is_open: true,
            takes_focus: true,
            draft,
            ..Self::default()
        };
    }

    /// Draws the dialog, if it is open, and does what the user asks.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        if !self.is_open {
            return;
        }
        let frame = DialogFrame {
            title: NAME,
            purpose: "Writes the bookmarked lines and their notes to a folder, raw or redacted.",
            width: sizes::EVIDENCE_DIALOG,
        };
        let modal = show_titled(ui, palette, frame, |ui| {
            self.draw_content(ui, palette, workbench)
        });
        let escaped = modal.should_close();
        let asked = modal.inner;
        if asked.preview.revealed {
            self.reveals_preview = false;
        }
        if asked.preview.previews {
            self.reveals_preview = true;
            workbench.preview_redaction(&self.draft);
            ui.ctx().request_repaint();
        }
        if let Some(destination) = asked.export
            && let Some(kind) = self.choice.take()
        {
            self.asked = true;
            // Enter left the field; the keyboard stays in the dialog.
            self.takes_focus = true;
            let choice = match kind {
                Kind::Raw => EvidenceChoice::Raw,
                Kind::Redacted => EvidenceChoice::Redacted(self.draft.clone()),
            };
            workbench.export_bookmarks(destination, choice);
            // The answer comes from a worker, which wakes the window.
            ui.ctx().request_repaint();
        }
        if asked.preview.cancels || escaped {
            workbench.cancel_redaction_preview();
        }
        if asked.cancels || escaped {
            workbench.cancel_evidence_export();
        }
        if asked.closes || escaped {
            self.is_open = false;
        }
    }

    fn draw_content(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) -> Asked {
        let mut asked = Asked::default();
        let pick = workbench.evidence_pick();
        ui.label(pick_text(pick));
        let status = workbench.evidence_export().filter(|_| self.asked);
        let exporting = status.is_some_and(|one| one.stage() == &EvidenceStage::Exporting);
        let previewing = workbench
            .redaction_preview()
            .is_some_and(|one| one.stage() == &RedactionStage::Previewing);

        // What a small window has no room for scrolls; the folder, what was
        // done and the last button stay.
        let room = ui.ctx().content_rect().max.y - ui.cursor().min.y - sizes::EVIDENCE_CHROME;
        ScrollArea::vertical()
            .id_salt("evidence choices")
            .max_height(room.max(sizes::CONTROL_HEIGHT))
            .min_scrolled_height(sizes::CONTROL_HEIGHT)
            .show(ui, |ui| {
                ui.label("What leaves Logsy:");
                for (kind, text) in [(Kind::Raw, RAW), (Kind::Redacted, REDACTED)] {
                    let option = radio(ui, palette, self.choice == Some(kind), text);
                    follow_focus(ui, &option, palette);
                    if option.clicked() {
                        self.choice = Some(kind);
                    }
                }
                if self.choice == Some(Kind::Redacted) {
                    let can_preview = pick.records > 0 && !exporting && !previewing;
                    asked.preview = self.draw_rules(ui, palette, workbench, can_preview);
                }
            });

        let can_export = match self.choice {
            None => {
                ui.label("Choose raw or redacted first.");
                false
            }
            Some(Kind::Raw) => pick.records > 0,
            Some(Kind::Redacted) => {
                let previewed = workbench.is_redaction_previewed(&self.draft);
                if !previewed {
                    ui.label("Preview the redaction before exporting it.");
                }
                previewed
            }
        };
        let can_export = can_export && !exporting && !previewing;
        let take_focus = std::mem::take(&mut self.takes_focus);
        ui.horizontal_wrapped(|ui| {
            asked.export = self.path.draw(ui, palette, take_focus, can_export);
        });
        if let Some(status) = status {
            let label = ui.label(status_text(status));
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        }
        ui.horizontal(|ui| {
            let button = if exporting {
                Button::new("Cancel the export")
            } else {
                Button::new("Close")
            };
            let button = ui.add(button);
            mark_focus(ui, &button, palette);
            if button.clicked() {
                asked.cancels = exporting;
                asked.closes = !exporting;
            }
        });
        asked
    }

    /// The rules, their buttons and the preview. Enter in a field of a rule
    /// previews, as the button does, when `can_preview`.
    fn draw_rules(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &Workbench,
        can_preview: bool,
    ) -> PreviewAsked {
        ui.label("Rules, on each line of a record. A secret split over two lines is not found.");
        let focus = self.rule_focus.take();
        let mut removed = None;
        let mut entered = false;
        for (index, rule) in self.draft.rules.iter_mut().enumerate() {
            let row = draw_redaction_rule(ui, palette, index, rule, focus == Some(index));
            entered |= row.previews;
            if row.removes {
                removed = Some(index);
            }
        }
        if let Some(index) = removed {
            self.draft.remove(index);
        }
        let can_add = self.draft.rules.len() < MAX_QUERY_PATTERNS;
        let add = ui.add_enabled(can_add, Button::new("Add rule"));
        follow_focus(ui, &add, palette);
        if add.clicked() && self.draft.add() {
            self.rule_focus = Some(self.draft.rules.len() - 1);
        }
        let reveal = self.reveals_preview;
        let mut asked = draw_preview(ui, palette, workbench, &self.draft, (can_preview, reveal));
        asked.previews |= entered && can_preview;
        asked
    }
}
