//! One source in the table "How sources are read": its profile, its time
//! zone when the profile needs one, its state, and the button that opens
//! its setup drawer.

use eframe::egui::{Button, ComboBox, Id, Key, Response, RichText, TextEdit, Ui};
use logsy_model::SourceId;
use logsy_parser::BuiltinProfile;

use super::focus_mark::{follow_focus, mark_focus};
use super::reading_mark::draw_reading_mark;
use super::{Palette, sizes};
use crate::source_reading::{DraftProfile, ReadingDraft};
use crate::{DisplayText, ReadingChoiceError, ReadingLabel, ReadingSuggestion};

/// What is entered for one source in the table.
pub(super) struct TableRow {
    pub(super) source: SourceId,
    pub(super) title: String,
    pub(super) draft: ReadingDraft,
    /// Whether the user chose "Not read" in this row.
    pub(super) declines: bool,
    /// How the source is read now, for a row whose profile is not chosen.
    pub(super) label: Option<ReadingLabel>,
    pub(super) suggestion: Option<ReadingSuggestion>,
    /// Why the choice cannot be taken.
    pub(super) problem: Option<String>,
    /// Whether the time zone field takes the keyboard next.
    zone_takes_focus: bool,
}

/// What the user asked for in a row.
#[derive(Default)]
pub(super) struct RowAsked {
    /// Enter was pressed in a field.
    pub(super) entered: bool,
    /// The drawer of the source was asked for.
    pub(super) opens_drawer: bool,
}

impl TableRow {
    pub(super) fn new(source: SourceId, title: &str, draft: ReadingDraft) -> Self {
        Self {
            source,
            title: safe(title),
            draft,
            declines: false,
            label: None,
            suggestion: None,
            problem: None,
            zone_takes_focus: false,
        }
    }

    /// The state the row shows: what the entered choice lacks, the
    /// profile's name, or how the source is read now.
    pub(super) fn state(&mut self, names: &[(BuiltinProfile, String)]) -> ReadingLabel {
        match self.draft.lacks() {
            Some(ReadingChoiceError::NoTimeZone) => return ReadingLabel::NeedsTimeZone,
            Some(ReadingChoiceError::NoYear) => return ReadingLabel::NeedsYear,
            _ => {}
        }
        if self.declines {
            return ReadingLabel::TextOnly;
        }
        match self.draft.profile {
            DraftProfile::Builtin(builtin) => {
                ReadingLabel::Profile(name_of(names, builtin).to_owned())
            }
            DraftProfile::Yours => {
                let yours = self.draft.yours().map(|yours| yours.name.as_str());
                ReadingLabel::Profile(yours.unwrap_or("Saved profile").to_owned())
            }
            DraftProfile::None => match self.label.clone() {
                // Chosen in another row before, and taken away here.
                Some(ReadingLabel::Profile(_)) | None => ReadingLabel::TextOnly,
                Some(label) => label,
            },
        }
    }

    /// Whether "Use all suggestions" sets this row: it has no profile, and
    /// the suggestion for it needs nothing more (review finding #10).
    pub(super) fn takes_suggestion_alone(&self) -> bool {
        self.draft.profile == DraftProfile::None
            && !self.declines
            && self.suggestion.is_some_and(|found| found.is_complete())
    }

    /// Sets the suggested profile, if the row takes it alone.
    pub(super) fn use_suggestion_alone(&mut self) {
        if self.takes_suggestion_alone()
            && let Some(builtin) = self.suggestion.and_then(|found| found.profile)
        {
            self.draft.profile = DraftProfile::Builtin(builtin);
        }
    }

    /// Draws the row, as one row of the table's grid.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        names: &[(BuiltinProfile, String)],
        takes_focus: bool,
    ) -> RowAsked {
        let mut asked = RowAsked::default();
        let state = self.state(names);
        // One row of the table's grid: the name, the profile, then the
        // state with the time zone when it is needed, the buttons and what
        // is wrong, which wrap in a narrow window.
        ui.label(RichText::new(self.title.as_str()).strong());
        let profile = self.draw_profile(ui, palette, names);
        if takes_focus {
            profile.request_focus();
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = sizes::SPACE;
            ui.horizontal_wrapped(|ui| {
                if self.draft.needs().is_some_and(|needs| needs.time_zone) {
                    asked.entered |= self.draw_zone(ui, palette);
                }
                draw_reading_mark(ui, palette, &state);
                ui.label(safe(&state.to_string()));
                ui.add_space(sizes::GROUP_GAP - ui.spacing().item_spacing.x);
                self.draw_use(ui, palette, names);
                let open = ui.add(Button::new("Setup…"));
                let name = format!("Open the setup of {}", self.title);
                ui.ctx()
                    .accesskit_node_builder(open.id, |node| node.set_label(name));
                follow_focus(ui, &open, palette);
                asked.opens_drawer = open.clicked();
            });
            if let Some(problem) = &self.problem {
                ui.label(problem.as_str());
            }
        });
        ui.end_row();
        asked
    }

    fn draw_zone(&mut self, ui: &mut Ui, palette: &Palette) -> bool {
        let field = TextEdit::singleline(&mut self.draft.zone)
            .id(Id::unique(("Time zone", self.source)))
            .hint_text("Time zone")
            .desired_width(sizes::ZONE_FIELD);
        let response = ui.add(field);
        let name = format!("Time zone of {}", self.title);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
        if std::mem::take(&mut self.zone_takes_focus) {
            response.request_focus();
        }
        follow_focus(ui, &response, palette);
        response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
    }

    fn draw_profile(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        names: &[(BuiltinProfile, String)],
    ) -> Response {
        let none = "Not read";
        let saved = self.draft.yours().map(|yours| yours.name.clone());
        let mut chosen = (self.draft.profile, self.declines);
        let selected = match self.draft.profile {
            DraftProfile::None => none.to_owned(),
            DraftProfile::Builtin(builtin) => name_of(names, builtin).to_owned(),
            DraftProfile::Yours => saved.clone().unwrap_or_default(),
        };
        let combo = ComboBox::from_id_salt(("profile", self.source))
            .selected_text(safe(&selected))
            .width(sizes::ZONE_FIELD)
            .show_ui(ui, |ui| {
                let mut option = |ui: &mut Ui, value: DraftProfile, name: &str| {
                    let is_none = value == DraftProfile::None;
                    let option = ui.selectable_value(&mut chosen, (value, is_none), safe(name));
                    mark_focus(ui, &option, palette);
                };
                option(ui, DraftProfile::None, none);
                for (builtin, name) in names {
                    option(ui, DraftProfile::Builtin(*builtin), name);
                }
                if let Some(saved) = &saved {
                    option(ui, DraftProfile::Yours, saved);
                }
            });
        (self.draft.profile, self.declines) = chosen;
        let response = combo.response;
        let name = format!("Profile of {}", self.title);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
        follow_focus(ui, &response, palette);
        response
    }

    /// "Use" for the suggestion, which sets only the profile; the keyboard
    /// goes to the time zone if that is missing.
    fn draw_use(&mut self, ui: &mut Ui, palette: &Palette, names: &[(BuiltinProfile, String)]) {
        let Some(builtin) = self.suggestion.and_then(|found| found.profile) else {
            return;
        };
        if self.draft.profile == DraftProfile::Builtin(builtin) {
            return;
        }
        let used = ui.button("Use");
        let name = format!(
            "Use the suggested profile, {}, for {}",
            name_of(names, builtin),
            self.title
        );
        ui.ctx()
            .accesskit_node_builder(used.id, |node| node.set_label(name));
        follow_focus(ui, &used, palette);
        if used.clicked() {
            self.draft.profile = DraftProfile::Builtin(builtin);
            self.declines = false;
            self.zone_takes_focus = self.draft.lacks() == Some(ReadingChoiceError::NoTimeZone);
            ui.ctx().request_repaint();
        }
    }
}

fn name_of(names: &[(BuiltinProfile, String)], builtin: BuiltinProfile) -> &str {
    let name = names.iter().find(|(one, _)| *one == builtin);
    name.map_or("", |(_, name)| name.as_str())
}

/// Names and reasons can quote files.
pub(super) fn safe(text: &str) -> String {
    DisplayText::new(text, 0, 400).text().to_owned()
}
