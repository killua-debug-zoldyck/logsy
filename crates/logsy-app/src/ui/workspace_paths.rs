//! The review of a saved workspace's paths before any of them is opened
//! (ADR 0019): each path with its reach, network paths said, and the three
//! choices. Nothing is accessed until the user chooses.

use eframe::egui::{Align2, FontId, Ui, pos2, vec2};
use logsy_io::PathReach;
use logsy_workspace::SavedInvestigation;

use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::mark_focus;
use super::row_list::{RowList, Rows};
use super::{Palette, sizes};
use crate::{DisplayText, Workbench};

/// The title of the dialog.
const TITLE: &str = "Open workspace";

/// The most paths shown at once; more scroll in the list.
const SHOWN_PATHS: f32 = 8.0;

enum Decision {
    Cancel,
    SkipNetwork,
    OpenAll,
}

/// Asks before a workspace's sources are opened, while the workbench has a
/// saved workspace waiting for consent.
#[derive(Default)]
pub(super) struct WorkspaceReview {
    paths: Option<WorkspacePaths>,
}

impl WorkspaceReview {
    /// Draws the dialog while a workspace waits for consent, and passes the
    /// choice on.
    pub(super) fn draw(&mut self, ui: &Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(saved) = workbench.workspace_preview() else {
            self.paths = None;
            return;
        };
        let tabs = workbench.session().tabs().len();
        let paths = self.paths.get_or_insert_with(|| WorkspacePaths::new(saved));
        let Some(choice) = paths.draw(ui, palette, tabs, saved) else {
            return;
        };
        match choice {
            Decision::OpenAll => workbench.confirm_workspace(true),
            Decision::SkipNetwork => workbench.confirm_workspace(false),
            Decision::Cancel => workbench.cancel_workspace(),
        }
        self.paths = None;
        ui.ctx().request_repaint();
    }
}

struct WorkspacePaths {
    list: RowList,
    reach: Vec<PathReach>,
    network: bool,
}

impl WorkspacePaths {
    fn new(saved: &SavedInvestigation) -> Self {
        let reach: Vec<_> = saved.paths().map(|(_, reach)| reach).collect();
        let network = reach.contains(&PathReach::Network);
        let mut list = RowList::new("Workspace source paths");
        list.take_focus();
        Self {
            reach,
            list,
            network,
        }
    }

    fn draw(
        &mut self,
        ui: &Ui,
        palette: &Palette,
        tabs: usize,
        saved: &SavedInvestigation,
    ) -> Option<Decision> {
        let frame = DialogFrame {
            title: TITLE,
            purpose: "Check these paths before Logsy opens them.",
            width: sizes::FOLDER_DIALOG,
        };
        let network = self.network;
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| self.draw_paths(ui, palette, tabs, saved),
            |ui, choice| {
                let mut button = |text| {
                    let button = ui.button(text);
                    mark_focus(ui, &button, palette);
                    button.clicked()
                };
                if button("Cancel") {
                    *choice = Some(Decision::Cancel);
                }
                if network && button("Skip network sources") {
                    *choice = Some(Decision::SkipNetwork);
                }
                let open = if network {
                    "Open including network"
                } else {
                    "Open sources"
                };
                if button(open) {
                    *choice = Some(Decision::OpenAll);
                }
            },
        );
        if modal.should_close() {
            return Some(Decision::Cancel);
        }
        modal.inner
    }

    fn draw_paths(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        tabs: usize,
        saved: &SavedInvestigation,
    ) -> Option<Decision> {
        ui.label(question(self.reach.len(), tabs));
        if self.network {
            ui.label(
                "Windows may send credentials to network hosts. Skipping network sources \
                 leaves their tabs and bookmarks in the original file. Save the subset as a new file.",
            );
        }
        let speak = |i: u64| {
            let index = i as usize;
            let kind = match self.reach[index] {
                PathReach::Network => "NETWORK",
                PathReach::Drive => "Drive",
                PathReach::Relative => "Relative",
            };
            let path = saved.sources[index].path.to_string_lossy();
            format!("{kind}   {}", DisplayText::new(&path, 0, usize::MAX).text())
        };
        let rows = Rows {
            name: "Workspace source paths",
            count: self.reach.len() as u64,
            speak: &speak,
            draw: &|painter, place, index| {
                painter.text(
                    pos2(place.min.x + sizes::SPACE, place.center().y),
                    Align2::LEFT_CENTER,
                    speak(index),
                    FontId::proportional(sizes::INTERFACE_TEXT),
                    palette.primary_text,
                );
            },
        };
        // No higher than a small window has room for, with the buttons below.
        let room = ui.ctx().content_rect().max.y - ui.cursor().min.y - sizes::DIALOG_CHROME;
        let wanted = (self.reach.len() as f32).clamp(1.0, SHOWN_PATHS) * sizes::LIST_ROW;
        let height = wanted.min(room).max(sizes::LIST_ROW);
        let size = vec2(ui.available_width(), height);
        let list = &mut self.list;
        let left = ui.allocate_ui(size, |ui| {
            ui.set_min_size(size);
            list.draw(ui, palette, &rows).left
        });
        left.inner.then_some(Decision::Cancel)
    }
}

/// What opening the workspace does, in words that fit its counts.
fn question(sources: usize, tabs: usize) -> String {
    let sources = match sources {
        1 => "1 source".to_owned(),
        n => format!("{n} sources"),
    };
    let tabs = match tabs {
        0 => "Clear closed tabs.".to_owned(),
        1 => "Replace the open tab and clear closed tabs.".to_owned(),
        n => format!("Replace all {n} open tabs and clear closed tabs."),
    };
    format!("Open {sources}? {tabs} Unsaved changes will be lost.")
}
