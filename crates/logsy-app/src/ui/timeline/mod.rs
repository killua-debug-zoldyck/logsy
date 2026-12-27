//! The timeline tab: a bar with how far it is and what is missing,
//! the filters and the list.

mod timeline_bar;
mod timeline_filters;
mod timeline_left_out;
mod timeline_list;
mod timeline_notes;
mod timeline_text;

use eframe::egui::{Frame, Margin, ScrollArea, Ui};

use self::timeline_bar::{draw_bar, draw_moment_button};
use self::timeline_filters::FilterForm;
use self::timeline_list::TimelineList;
use self::timeline_notes::NotesView;
use super::{Palette, sizes};
use crate::Workbench;

/// What the user asks for in the timeline tab that the window does.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    pub(super) chooses_sources: bool,
    pub(super) shows_moment: bool,
}

/// What is on screen of the timeline tab, besides the state itself.
#[derive(Default)]
pub(super) struct TimelineView {
    notes: NotesView,
    filters: FilterForm,
    list: TimelineList,
}

impl TimelineView {
    /// The marked row of the timeline that is shown.
    pub(super) fn marked(&self, workbench: &Workbench) -> Option<usize> {
        self.list.marked(workbench.timeline()?)
    }

    /// Draws the tab into the rest of `ui`. Returns what the user asks of the
    /// rest of the window.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> Asked {
        // Like the other bars, on which a field can be told from what is
        // around it; the rows of the list have their own space.
        let margin = Margin::symmetric((2.0 * sizes::SPACE) as i8, sizes::SPACE as i8);
        let frame = Frame::new().fill(palette.surface).inner_margin(margin);
        let height = ui.available_height();
        let least = sizes::TIMELINE_LIST_ROWS * sizes::LIST_ROW;
        let kept = (height * sizes::TIMELINE_LIST_SHARE).max(least);
        let marked = self.marked(workbench);
        let asked = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let asked = draw_bar(ui, workbench);
            // What is above the list takes what the list does not keep, and
            // scrolls in that.
            let taken = height - ui.available_height();
            let room = (height - taken - kept).max(sizes::CONTROL_HEIGHT);
            let above = ScrollArea::vertical()
                .id_salt("above the timeline")
                .max_height(room)
                .min_scrolled_height(sizes::CONTROL_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let is_marked = marked.is_some();
                    let pressed = draw_moment_button(ui, palette, workbench, is_marked);
                    self.notes.draw(ui, palette, workbench);
                    self.filters.draw(ui, palette, workbench);
                    pressed
                });
            self.filters.draw_problem(ui);
            (asked, above.inner)
        });
        let (asked, shows_moment) = asked.inner;
        if asked.builds {
            workbench.build_timeline_now();
        }
        if asked.cancels {
            workbench.cancel_timeline();
        }
        if asked.builds || asked.cancels {
            ui.ctx().request_repaint();
        }
        self.list.draw(ui, palette, workbench);
        // The bar was drawn before the list could change its mark.
        if self.marked(workbench) != marked {
            ui.ctx().request_repaint();
        }
        Asked {
            chooses_sources: asked.chooses_sources,
            shows_moment,
        }
    }
}
