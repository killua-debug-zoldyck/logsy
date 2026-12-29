//! The parser preview: what a profile makes of one source, record by record,
//! drawn in the dialog that asked for it.

mod preview_list;
mod preview_text;
#[cfg(test)]
mod preview_text_tests;

use eframe::egui::accesskit::Live;
use eframe::egui::{Sense, Ui, UiBuilder, vec2};

use self::preview_list::PreviewList;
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

    /// The name of the source previewed.
    pub(super) fn title(&self) -> &str {
        &self.title
    }

    /// Whether Back takes the keyboard in this frame, once.
    pub(super) fn takes_focus(&mut self) -> bool {
        std::mem::take(&mut self.takes_focus)
    }

    /// Draws it into the body of its dialog, whose footer holds Back.
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) {
        // What can be seen of the dialog's body, so that nothing of the
        // preview scrolls out of it: its own parts scroll instead.
        let room = ui.clip_rect().bottom() - ui.cursor().top();
        let height = room.clamp(sizes::CONTROL_HEIGHT, sizes::PREVIEW_HEIGHT);
        // Said at once, or the dialog keeps the height of its first frame.
        ui.set_height(height);
        let top = ui.cursor().top();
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
    }
}

/// A line that screen readers say when it changes.
fn said(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}
