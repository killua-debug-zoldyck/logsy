//! The header of the Events chart area: its name, how far the count is and
//! what it holds, where in time it is, and what to do: cancel or count
//! again, expand or shrink, hide, and how sources are read.

use eframe::egui::{Button, Label, RichText, Ui};

use super::frequency_text::{breadcrumb, stage_text};
use crate::ui::Palette;
use crate::ui::focus_mark::follow_focus;
use crate::ui::sizes;
use crate::{FrequencyStage, Workbench};

/// What the user asks for in the header.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HeaderAsked {
    pub(super) chooses_sources: bool,
    pub(super) counts: bool,
    pub(super) cancels: bool,
    pub(super) resizes: bool,
    pub(super) hides: bool,
}

/// Draws the header of the area, `expanded` or a strip. With `focus_size`,
/// the button that expands or shrinks it gets the keyboard: there is no
/// plot to take it.
pub(super) fn draw_header(
    ui: &mut Ui,
    palette: &Palette,
    workbench: &Workbench,
    expanded: bool,
    focus_size: bool,
) -> HeaderAsked {
    let mut asked = HeaderAsked::default();
    let Some(active) = workbench.frequency() else {
        return asked;
    };
    let stage = active.stage();
    ui.horizontal_wrapped(|ui| {
        ui.add(Label::new(
            RichText::new("Events").size(sizes::HEADING).strong(),
        ));
        ui.label(stage_text(active, workbench));
        ui.label(breadcrumb(workbench.frequency_choice()));
        ui.label("Times are UTC.");
        if stage == &FrequencyStage::Counting {
            let cancel = ui.button("Cancel");
            follow_focus(ui, &cancel, palette);
            asked.cancels = cancel.clicked();
        }
        let again = matches!(
            stage,
            FrequencyStage::Counted | FrequencyStage::Failed(_) | FrequencyStage::Cancelled
        );
        if again {
            let count = ui.button("Count again");
            follow_focus(ui, &count, palette);
            asked.counts = count.clicked();
        }
        let size = ui.button(if expanded { "Shrink" } else { "Expand" });
        let name = if expanded {
            "Shrink the Events chart to a strip"
        } else {
            "Expand the Events chart"
        };
        ui.ctx()
            .accesskit_node_builder(size.id, |node| node.set_label(name));
        if focus_size {
            size.request_focus();
        }
        follow_focus(ui, &size, palette);
        asked.resizes = size.clicked();
        let hide = ui.button("Hide");
        ui.ctx()
            .accesskit_node_builder(hide.id, |node| node.set_label("Hide the Events chart"));
        follow_focus(ui, &hide, palette);
        asked.hides = hide.clicked();
        let sources = !workbench.session().sources().is_empty();
        let choose = ui.add_enabled(sources, Button::new("How sources are read"));
        follow_focus(ui, &choose, palette);
        asked.chooses_sources = choose.clicked();
    });
    asked
}
