use eframe::egui::{Align, Layout, RichText, Ui};

use super::MainView;
use crate::ui::number_text::grouped;
use crate::{Progress, SourceStage};

impl MainView {
    /// What is said where no log can be drawn.
    pub(super) fn draw_nothing_to_show(&mut self, ui: &mut Ui) {
        let session = self.workbench.session();
        let active = session.active();
        let opened = active
            .and_then(|tab| session.tab(tab)?.source())
            .and_then(|source| session.source(source));
        let source = opened.map(|source| source.id());
        let stage = opened.map(|source| source.stage().clone());
        let is_folder = opened.is_some_and(|source| source.is_chosen_folder());
        let Some(tab) = active else {
            self.draw_welcome(ui);
            return;
        };
        match stage {
            Some(SourceStage::Failed { reason }) => {
                self.message(
                    ui,
                    "This file is not open",
                    crate::DisplayText::new(&reason, 0, 4096).text(),
                );
                ui.vertical_centered(|ui| {
                    if ui.button("Try again").clicked() {
                        self.workbench.retry(tab);
                        ui.ctx().request_repaint();
                    }
                });
            }
            Some(SourceStage::Opening | SourceStage::Open(_)) => {
                let progress = source.and_then(|id| session.opening_progress(id));
                self.message(ui, "Opening", &progress_text(progress));
                if is_folder {
                    ui.vertical_centered(|ui| {
                        let cancel = ui.button("Cancel");
                        let cancel = cancel.on_hover_text("No file of the folder is opened then");
                        if cancel.clicked() {
                            // Closing its tab cancels it.
                            self.workbench.session_mut().close(tab);
                            ui.ctx().request_repaint();
                        }
                    });
                }
            }
            // A timeline tab draws itself.
            None => {}
        }
    }

    pub(super) fn message(&self, ui: &mut Ui, title: &str, text: &str) {
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.heading(title);
            ui.label(RichText::new(text).color(self.palette.secondary_text));
        });
    }
}

/// How far opening a folder is.
fn progress_text(progress: Option<Progress>) -> String {
    let files = |count: u64| {
        let noun = if count == 1 { "file" } else { "files" };
        format!("{} {noun}", grouped(count))
    };
    match progress {
        None => String::new(),
        Some(Progress {
            completed,
            total: None,
        }) => format!("{} found so far", files(completed)),
        Some(Progress {
            completed,
            total: Some(total),
        }) => format!("{} of {}", grouped(completed), files(total)),
    }
}
