//! "Range…" of the Events chart: the exact From and Before times, in
//! UTC, to count in. They act when they are applied, because a count reads
//! the files again.

use eframe::egui::accesskit::Live;
use eframe::egui::{Id, TextEdit, Ui};

use super::frequency_text::safe;
use crate::ui::entered::is_entered;
use crate::ui::focus_mark::follow_focus;
use crate::ui::{Palette, sizes};
use crate::{FrequencyChoice, Workbench, parse_time_range, time_range_input};

/// The times entered and not applied yet.
#[derive(Default)]
pub(super) struct RangeForm {
    /// The choice the fields were filled from.
    loaded: Option<FrequencyChoice>,
    from: String,
    to: String,
    /// Why nothing was counted.
    problem: Option<String>,
}

impl RangeForm {
    /// Draws the fields and Count; counts the range when it is applied.
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let choice = workbench.frequency_choice().clone();
        self.load(&choice);
        let mut applies = false;
        ui.horizontal_wrapped(|ui| {
            let mut field = |ui: &mut Ui, text: &mut String, hint: &str, name: &str| {
                let field = TextEdit::singleline(text)
                    .id(Id::unique(("events range", hint)))
                    .hint_text(hint)
                    .desired_width(sizes::TIME_FIELD);
                let response = ui.add(field).accessible_name(name);
                follow_focus(ui, &response, palette);
                applies |= is_entered(ui, &response);
            };
            field(
                ui,
                &mut self.from,
                "From (UTC)",
                "Count from this time on, in UTC: YYYY-MM-DD HH:MM",
            );
            field(
                ui,
                &mut self.to,
                "Before (UTC)",
                "Count before this time, in UTC: YYYY-MM-DD HH:MM",
            );
            let count = ui.button("Count");
            ui.ctx()
                .accesskit_node_builder(count.id, |node| node.set_label("Count this range"));
            follow_focus(ui, &count, palette);
            applies |= count.clicked();
        });
        if let Some(problem) = &self.problem {
            let label = ui.label(problem);
            ui.ctx()
                .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        }
        if !applies {
            return;
        }
        match parse_time_range(&self.from, &self.to) {
            Ok(range) => {
                self.problem = None;
                workbench.set_frequency_choice(FrequencyChoice { range, ..choice });
                ui.ctx().request_repaint();
            }
            Err(error) => self.problem = Some(safe(&error.to_string())),
        }
    }

    /// Fills the fields when the choice is another than the one they show.
    fn load(&mut self, choice: &FrequencyChoice) {
        if self.loaded.as_ref() == Some(choice) {
            return;
        }
        (self.from, self.to) = choice.range.map(time_range_input).unwrap_or_default();
        self.problem = None;
        self.loaded = Some(choice.clone());
    }
}
