//! The notes of the timeline: what the user has to know about it, in an area
//! of its own height that the keyboard scrolls.

use std::collections::BTreeSet;

use eframe::egui::accesskit::Live;
use eframe::egui::{Label, ScrollArea, Sense, Ui};

use super::timeline_left_out::left_out_groups;
use super::timeline_text::notes;
use crate::ui::focus_mark::{follow_focus, follow_inside};
use crate::ui::{Palette, sizes};
use crate::{TimelineStage, Workbench};

/// What is on screen of the notes, besides their text.
#[derive(Default)]
pub(super) struct NotesView {
    /// The kinds of the groups whose sources are shown.
    shown: BTreeSet<&'static str>,
    /// Whether they did not all fit when they were drawn last. Only then they
    /// take the keyboard, which scrolls to them.
    overflows: bool,
}

impl NotesView {
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) {
        let Some(active) = workbench.timeline() else {
            return;
        };
        let lines = notes(active, workbench);
        let groups = left_out_groups(active.left_out());
        if lines.is_empty() && groups.is_empty() {
            self.overflows = false;
            return;
        }
        let is_building = active.stage() == &TimelineStage::Building;
        let overflows = self.overflows;
        let mut at_line = None;
        let mut at_button = None;
        let mut line = |ui: &mut Ui, text: &str| {
            let sense = if overflows {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            };
            let label = ui.add(Label::new(text).sense(sense));
            at_line = follow_focus(ui, &label, palette).or(at_line);
        };
        let area = ScrollArea::vertical()
            .id_salt("timeline notes")
            .max_height(sizes::TIMELINE_NOTES)
            .min_scrolled_height(sizes::CONTROL_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // Not while it is built: the numbers change all the time.
                if !is_building {
                    ui.ctx()
                        .accesskit_node_builder(ui.unique_id(), |node| node.set_live(Live::Polite));
                }
                for text in &lines {
                    line(ui, text);
                }
                for group in &groups {
                    let Some(summary) = &group.summary else {
                        group.lines.iter().for_each(|text| line(ui, text));
                        continue;
                    };
                    let is_shown = self.shown.contains(group.kind);
                    ui.horizontal_wrapped(|ui| {
                        line(ui, summary);
                        let name = if is_shown { "Hide them" } else { "Show them" };
                        let button = ui.button(name);
                        at_button = follow_focus(ui, &button, palette).or(at_button);
                        if button.clicked() {
                            if !self.shown.remove(group.kind) {
                                self.shown.insert(group.kind);
                            }
                            ui.ctx().request_repaint();
                        }
                    });
                    if is_shown {
                        group.lines.iter().for_each(|text| line(ui, text));
                    }
                }
            });
        if let Some(at) = at_line.or(at_button) {
            follow_inside(ui, area.inner_rect, at);
        }
        let overflows = area.content_size.y > area.inner_rect.height() + 0.5;
        if overflows != self.overflows {
            self.overflows = overflows;
            ui.ctx().request_repaint();
        }
    }
}
