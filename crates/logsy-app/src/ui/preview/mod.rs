//! The parser preview: what a profile makes of one source, record by record,
//! drawn in the dialog that asked for it.

mod preview_list;
mod preview_text;
#[cfg(test)]
mod preview_text_tests;

use eframe::egui::accesskit::Live;
use eframe::egui::{Label, Sense, Ui, UiBuilder, vec2};

use self::preview_list::PreviewList;
use super::focus_mark::mark_focus;
use super::scrolled_lines::ScrolledLines;
use super::{Palette, sizes};
use crate::{PreviewStage, Workbench};

/// What is on screen of the preview, besides the state itself.
pub(super) struct PreviewView {
    /// The name of the source.
    title: String,
    totals: ScrolledLines,
    list: PreviewList,
    record: ScrolledLines,
    takes_focus: bool,
}

impl PreviewView {
    pub(super) fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            totals: ScrolledLines::new("preview totals"),
            list: PreviewList::default(),
            record: ScrolledLines::new("previewed record"),
            takes_focus: true,
        }
    }

    /// Draws it. Returns whether the user goes back.
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) -> bool {
        let room = ui.ctx().content_rect().height() - sizes::PREVIEW_CHROME;
        let height = room.clamp(sizes::CONTROL_HEIGHT, sizes::PREVIEW_HEIGHT);
        // Said at once, or the dialog keeps the height of its first frame.
        ui.set_height(height);
        let top = ui.cursor().top();
        let back = self.draw_heading(ui, palette);
        match workbench.preview_state().map(|preview| &preview.stage) {
            None => said(ui, "The source was closed."),
            Some(PreviewStage::Reading) => said(ui, "Reading..."),
            Some(PreviewStage::Failed(why)) => said(ui, &preview_text::failed(why)),
            Some(PreviewStage::Ready(report)) => {
                if workbench.is_preview_stale() {
                    said(ui, preview_text::STALE);
                }
                let left = (height - (ui.cursor().top() - top)).max(0.0);
                let totals = preview_text::summary(report);
                let share = left * sizes::PREVIEW_TOTALS_SHARE;
                self.totals.draw(ui, palette, share, &totals);
                let record = left * sizes::PREVIEW_RECORD_SHARE;
                let spacing = 2.0 * ui.spacing().item_spacing.y;
                let list =
                    (height - (ui.cursor().top() - top) - record - spacing).max(sizes::LIST_ROW);
                let size = vec2(ui.available_width(), list);
                let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                let mut child = ui.new_child(UiBuilder::new().max_rect(area));
                let marked = self.list.draw(&mut child, palette, report);
                let lines = preview_text::record(report, marked);
                self.record.draw(ui, palette, record, &lines);
            }
        }
        back
    }

    /// The button that leads back and what is previewed.
    fn draw_heading(&mut self, ui: &mut Ui, palette: &Palette) -> bool {
        ui.horizontal(|ui| {
            let back = ui.button("Back");
            mark_focus(ui, &back, palette);
            if std::mem::take(&mut self.takes_focus) {
                back.request_focus();
                ui.ctx().request_repaint();
            }
            let name = format!("Preview of {}", self.title);
            ui.add(Label::new(eframe::egui::RichText::new(name).heading()).truncate());
            back.clicked()
        })
        .inner
    }
}

/// A line that screen readers say when it changes.
fn said(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}
