//! The bar above the timeline: how far it is and what to do about it.

use eframe::egui::{Button, Ui};

use super::timeline_text::state_text;
use crate::ui::Palette;
use crate::ui::focus_mark::follow_focus;
use crate::{TimelineStage, Workbench};

/// What the user asks for in the bar.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BarAsked {
    pub(super) chooses_sources: bool,
    pub(super) builds: bool,
    pub(super) cancels: bool,
}

const SHOW_MOMENT: &str = "Show this moment in other sources";
const UNMARKED: &str = "No event is marked.";

pub(super) fn draw_bar(ui: &mut Ui, workbench: &Workbench) -> BarAsked {
    let mut asked = BarAsked::default();
    let Some(active) = workbench.timeline() else {
        return asked;
    };
    let stage = active.stage();
    let is_building = stage == &TimelineStage::Building;
    ui.horizontal_wrapped(|ui| {
        ui.label("Times are UTC.");
        ui.label(state_text(active, workbench));
        if is_building {
            asked.cancels = ui.button("Cancel").clicked();
        }
        let again = match stage {
            TimelineStage::Built | TimelineStage::Failed(_) => Some("Build again"),
            TimelineStage::Cancelled => Some("Build"),
            TimelineStage::Waiting | TimelineStage::Building => None,
        };
        if let Some(name) = again {
            asked.builds = ui.button(name).clicked();
        }
        let sources = !workbench.session().sources().is_empty();
        let choose = ui.add_enabled(sources, Button::new("How sources are read"));
        asked.chooses_sources = choose.clicked();
    });
    asked
}

/// The button that shows the moment of the marked event in the other sources,
/// and why it cannot be used. Returns whether it is pressed.
pub(super) fn draw_moment_button(
    ui: &mut Ui,
    palette: &Palette,
    workbench: &Workbench,
    is_marked: bool,
) -> bool {
    let timeline = workbench.timeline();
    if timeline.is_none_or(|one| one.stage() != &TimelineStage::Built) {
        return false;
    }
    let mut pressed = false;
    ui.horizontal_wrapped(|ui| {
        let button = ui.add_enabled(is_marked, Button::new(SHOW_MOMENT));
        follow_focus(ui, &button, palette);
        if !is_marked {
            let name = format!("{SHOW_MOMENT}. {UNMARKED}");
            ui.ctx()
                .accesskit_node_builder(button.id, |node| node.set_label(name));
            ui.weak(UNMARKED);
        }
        pressed = button.clicked();
    });
    pressed
}
