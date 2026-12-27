//! The bar of the Metrics tab: how far reading is and what to do about it.

use eframe::egui::{Button, Ui};

use super::metrics_text::stage_text;
use crate::ui::Palette;
use crate::ui::focus_mark::mark_focus;
use crate::{MetricsStage, Workbench};

/// What the user asks for in the bar.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BarAsked {
    pub(super) chooses_sources: bool,
    pub(super) reads: bool,
    pub(super) cancels: bool,
}

pub(super) fn draw_bar(ui: &mut Ui, palette: &Palette, workbench: &Workbench) -> BarAsked {
    let mut asked = BarAsked::default();
    let Some(active) = workbench.metrics() else {
        return asked;
    };
    let stage = active.stage();
    ui.horizontal_wrapped(|ui| {
        ui.label("Times are UTC.");
        ui.label(stage_text(active, workbench));
        if stage == &MetricsStage::Reading {
            let cancel = ui.button("Cancel");
            mark_focus(ui, &cancel, palette);
            asked.cancels = cancel.clicked();
        }
        let again = matches!(
            stage,
            MetricsStage::Read | MetricsStage::Failed(_) | MetricsStage::Cancelled
        );
        if again {
            let read = ui.button("Chart again");
            mark_focus(ui, &read, palette);
            asked.reads = read.clicked();
        }
        let sources = !workbench.session().sources().is_empty();
        let choose = ui.add_enabled(sources, Button::new("How sources are read"));
        mark_focus(ui, &choose, palette);
        asked.chooses_sources = choose.clicked();
    });
    asked
}
