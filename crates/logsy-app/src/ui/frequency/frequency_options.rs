//! What the expanded Events chart counts: the sources, a query and the
//! field whose top occurrences are counted. They act when they are applied,
//! because each change reads the files again. The range is in
//! `range_form`.

use std::collections::BTreeSet;

use eframe::egui::{Id, TextEdit, Ui};
use logsy_model::SourceId;
use logsy_search::CaseSensitivity;

use crate::ui::check_marks::check_box;
use crate::ui::entered::is_entered;
use crate::ui::focus_mark::follow_focus;
use crate::ui::source_boxes::{applied_sources, chosen_sources, draw_source_boxes};
use crate::ui::{Palette, sizes};
use crate::{FrequencyChoice, SearchInput, Workbench};

/// What is entered and not applied yet.
#[derive(Default)]
pub(super) struct OptionsForm {
    /// The choice the fields were filled from.
    loaded: Option<FrequencyChoice>,
    /// The sources whose box the user changed.
    toggled: BTreeSet<SourceId>,
    query: SearchInput,
    top_field: String,
}

impl OptionsForm {
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let choice = workbench.frequency_choice().clone();
        self.load(&choice);
        let sources = chosen_sources(workbench);
        let salt = "events sources";
        draw_source_boxes(
            ui,
            palette,
            (salt, "Sources:"),
            choice.sources.as_ref(),
            &sources,
            &mut self.toggled,
        );
        let mut applies = false;
        ui.horizontal_wrapped(|ui| {
            let mut field = |ui: &mut Ui, text: &mut String, hint: &str, name: &str, width| {
                let field = TextEdit::singleline(text)
                    .id(Id::unique(("events option", hint)))
                    .hint_text(hint)
                    .desired_width(width);
                let response = ui.add(field).accessible_name(name);
                follow_focus(ui, &response, palette);
                applies |= is_entered(ui, &response);
            };
            field(
                ui,
                &mut self.query.text,
                "Count events that match",
                "Count events that match this text",
                sizes::SEARCH_FIELD,
            );
            let regex = check_box(ui, palette, &mut self.query.is_regex, "Regex");
            follow_focus(ui, &regex, palette);
            let mut is_exact = self.query.case == CaseSensitivity::Sensitive;
            let case = check_box(ui, palette, &mut is_exact, "Match case");
            follow_focus(ui, &case, palette);
            self.query.case = if is_exact {
                CaseSensitivity::Sensitive
            } else {
                CaseSensitivity::Insensitive
            };
            let word = check_box(ui, palette, &mut self.query.whole_word, "Whole word");
            follow_focus(ui, &word, palette);
            field(
                ui,
                &mut self.top_field,
                "Top values of field",
                "Count the top values of this field of the profiles",
                sizes::TIME_FIELD,
            );
            let count = ui.button("Count");
            ui.ctx().accesskit_node_builder(count.id, |node| {
                node.set_label("Count with these options")
            });
            follow_focus(ui, &count, palette);
            applies |= count.clicked();
        });
        if applies {
            let new = self.applied(&choice, &sources);
            workbench.set_frequency_choice(new);
            ui.ctx().request_repaint();
        }
    }

    /// Fills the fields when the choice is another than the one they show.
    fn load(&mut self, choice: &FrequencyChoice) {
        if self.loaded.as_ref() == Some(choice) {
            return;
        }
        self.toggled.clear();
        self.query = choice.query.clone().unwrap_or_default();
        self.top_field = choice.top_field.clone().unwrap_or_default();
        self.loaded = Some(choice.clone());
    }

    /// What applying the fields asks for; the range stays.
    fn applied(&self, choice: &FrequencyChoice, sources: &[(SourceId, String)]) -> FrequencyChoice {
        FrequencyChoice {
            sources: applied_sources(choice.sources.as_ref(), sources, &self.toggled),
            query: Some(self.query.clone()).filter(|query| !query.text.is_empty()),
            range: choice.range,
            top_field: Some(self.top_field.trim().to_owned()).filter(|field| !field.is_empty()),
        }
    }
}
