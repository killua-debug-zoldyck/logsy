//! The setup drawer of one source, on the right of the log, or over all of
//! it in a narrow window: the profile cards, the time zone and year when
//! the profile needs them, a live sample of the file as the chosen profile
//! reads it, and Apply. From it a profile file is loaded
//! and a profile of one's own is made in the editor, which takes the place
//! of the log (UI redesign phase 6). It keeps what is entered; what is read
//! with it is the workbench's matter.

mod field_table;
mod load_view;
mod profile_cards;
mod profile_editor_view;
mod profile_form_view;
mod sample_text;
mod sample_view;
mod time_fields;

use eframe::egui::accesskit::Live;
use eframe::egui::{Align, Button, Key, Layout, Rect, RichText, ScrollArea, Ui};
use logsy_io::SourceEncoding;
use logsy_model::SourceId;
use logsy_parser::{BuiltinProfile, ParserProfile, ProfileForm, ProfileLimits, copy_profile_text};

use self::load_view::{LoadDone, LoadPane};
use self::profile_cards::{CardAsked, CardId, CardsInput, ProfileCards, YourCard};
use self::profile_editor_view::{EditDone, EditPane};
use self::sample_view::SampleView;
use self::time_fields::{TimeFields, draw_time_fields};
use super::dialog::{DialogFrame, show_framed};
use super::focus_mark::follow_focus;
use super::focus_mark::mark_focus;
use super::preview::PreviewView;
use super::{Palette, sizes};
use crate::source_reading::{DraftProfile, ReadingDraft};
use crate::ui::buttons::add_primary;
use crate::{
    DisplayText, PreviewFrom, PreviewStage, ProfileCount, ReadingChoice, Suggested, Workbench,
    YourProfile,
};

/// The drawer, closed or open for one source.
#[derive(Default)]
pub(super) struct SetupDrawer {
    open: Option<Open>,
    /// The source whose drawer opens once the editor's changes are
    /// discarded.
    waiting: Option<SourceId>,
}

/// What the drawer shows.
enum Mode {
    /// The profile cards.
    Cards,
    /// "Load a profile file".
    Load(LoadPane),
    /// The profile editor.
    Edit(Box<EditPane>),
}

/// The drawer of one source.
struct Open {
    source: SourceId,
    title: String,
    draft: ReadingDraft,
    /// The names of the built-in profiles.
    names: Vec<(BuiltinProfile, String)>,
    /// Your profiles, with what each made of the sample.
    yours: Vec<YourCard>,
    mode: Mode,
    /// Where the sample starts.
    from: PreviewFrom,
    /// What the sample was last asked for, so that it is asked again only
    /// when that changes.
    sampled: Option<(Option<ReadingChoice>, PreviewFrom)>,
    cards: ProfileCards,
    sample: SampleView,
    /// The full preview, shown over the drawer until Back.
    full: Option<PreviewView>,
    /// Why Apply did nothing.
    problem: Option<String>,
    /// Whether "Open full preview" takes the keyboard back after the full
    /// preview.
    takes_focus_back: bool,
    /// Whether "Don't read this file" is chosen.
    declines: bool,
    /// Whether a control of the drawer had the keyboard in the frame before:
    /// egui lets go of it as Escape is pressed.
    had_focus: bool,
    /// Whether the file is UTF-8, so that the sample can show where things
    /// are in its lines.
    is_utf8: bool,
}

/// What the user did in the drawer that the window acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DrawerDone {
    /// The choice was applied; whether it is another than before.
    Applied(bool),
}

impl SetupDrawer {
    /// The source whose drawer is open.
    pub(super) fn source(&self) -> Option<SourceId> {
        self.open.as_ref().map(|open| open.source)
    }

    /// Whether the profile editor is open: it takes the place of the log.
    pub(super) fn is_editing(&self) -> bool {
        matches!(
            self.open.as_ref().map(|open| &open.mode),
            Some(Mode::Edit(_))
        )
    }

    /// Opens the drawer of `source` with what it has now, in place of any
    /// other. Opening the drawer that is open keeps what is entered. An
    /// editor with changes asks first whether to discard them.
    pub(super) fn open(&mut self, workbench: &mut Workbench, source: SourceId) {
        if self.source() == Some(source) {
            return;
        }
        if let Some(Mode::Edit(pane)) = self.open.as_mut().map(|open| &mut open.mode)
            && !pane.ask_close()
        {
            self.waiting = Some(source);
            return;
        }
        let Some(open) = workbench.session().source(source) else {
            return;
        };
        let draft = ReadingDraft::new(open.reading().clone());
        self.open_with(workbench, source, draft);
    }

    /// Opens the drawer of `source` with `draft`, as the table of sources
    /// hands one over.
    pub(super) fn open_with(
        &mut self,
        workbench: &mut Workbench,
        source: SourceId,
        draft: ReadingDraft,
    ) {
        let limits = ProfileLimits::default();
        let names = BuiltinProfile::ALL
            .into_iter()
            .filter_map(|builtin| Some((builtin, ParserProfile::name_of(builtin.text(), &limits)?)))
            .collect();
        let title = workbench.session().source_titles().remove(&source);
        workbench.suggest_reading(source);
        let declines = draft.profile == DraftProfile::None && workbench.is_declined(source);
        let mut open = Open {
            source,
            title: safe(&title.unwrap_or_default()),
            draft,
            names,
            yours: Vec::new(),
            mode: Mode::Cards,
            from: PreviewFrom::Start,
            sampled: None,
            cards: ProfileCards::default(),
            sample: SampleView::default(),
            full: None,
            problem: None,
            takes_focus_back: false,
            declines,
            had_focus: false,
            is_utf8: false,
        };
        open.know_yours(workbench);
        open.focus_chosen_card(workbench);
        workbench.close_preview();
        self.open = Some(open);
    }

    /// Closes it without applying anything.
    pub(super) fn close(&mut self, workbench: &mut Workbench) {
        if self.open.take().is_some() {
            workbench.close_preview();
        }
    }

    /// Draws the drawer into `ui`, which it fills. Returns what the window
    /// acts on.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> Option<DrawerDone> {
        let open = self.open.as_mut()?;
        if workbench.session().source(open.source).is_none() {
            self.close(workbench);
            return None;
        }
        open.ask_for_sample(workbench);
        let area = ui.max_rect();
        let had_focus = std::mem::replace(&mut open.had_focus, has_focus_in(ui, area));
        let escape = had_focus && ui.input(|input| input.key_pressed(Key::Escape));
        match &mut open.mode {
            Mode::Cards => {}
            Mode::Load(pane) => {
                let done = pane.draw(ui, palette, workbench);
                let done = done.or(escape.then_some(LoadDone::Cancel));
                return self.loaded(ui, workbench, done);
            }
            Mode::Edit(pane) => {
                let (title, sample) = (&open.title, &mut open.sample);
                // Escape in "Discard your changes?" keeps editing.
                let asking = pane.asks_discard();
                let mut done = pane.draw(ui, palette, workbench, title, sample, open.is_utf8);
                if escape && !asking && pane.ask_close() {
                    done = Some(EditDone::Close);
                }
                return self.edited(ui, workbench, done);
            }
        }
        let asked = open.draw_content(ui, palette, workbench);
        if open.full.is_some() {
            open.draw_full_preview(ui, palette, workbench);
            return None;
        }
        if asked.closes || escape {
            self.close(workbench);
            ui.ctx().request_repaint();
            return None;
        }
        if asked.applies {
            return self.apply(ui, workbench);
        }
        None
    }

    /// Applies what is entered, and closes the drawer if it was taken.
    fn apply(&mut self, ui: &Ui, workbench: &mut Workbench) -> Option<DrawerDone> {
        let done = self.open.as_mut()?.apply(workbench);
        if done.is_some() {
            self.close(workbench);
        }
        ui.ctx().request_repaint();
        done
    }

    /// Acts on what the load pane asked.
    fn loaded(
        &mut self,
        ui: &Ui,
        workbench: &mut Workbench,
        done: Option<LoadDone>,
    ) -> Option<DrawerDone> {
        let open = self.open.as_mut()?;
        let applies = match done? {
            LoadDone::Cancel => false,
            LoadDone::Loaded { profile, applies } => {
                open.choose_yours(profile);
                applies
            }
        };
        open.back_to_cards(workbench);
        ui.ctx().request_repaint();
        if applies {
            return self.apply(ui, workbench);
        }
        None
    }

    /// Acts on what the editor asked.
    fn edited(
        &mut self,
        ui: &Ui,
        workbench: &mut Workbench,
        done: Option<EditDone>,
    ) -> Option<DrawerDone> {
        let open = self.open.as_mut()?;
        let Some(done) = done else {
            // "Keep editing": the drawer asked for stays closed.
            if !self.is_changed_asking() {
                self.waiting = None;
            }
            return None;
        };
        ui.ctx().request_repaint();
        match done {
            EditDone::Close => {
                open.back_to_cards(workbench);
                if let Some(source) = self.waiting.take() {
                    self.open(workbench, source);
                }
                None
            }
            EditDone::Saved { profile, applies } => {
                open.choose_yours(profile);
                open.know_yours(workbench);
                if applies {
                    open.back_to_cards(workbench);
                    return self.apply(ui, workbench);
                }
                None
            }
        }
    }

    /// Whether the editor still asks whether to discard its changes.
    fn is_changed_asking(&self) -> bool {
        match self.open.as_ref().map(|open| &open.mode) {
            Some(Mode::Edit(pane)) => pane.asks_discard(),
            _ => false,
        }
    }
}

/// What the user asked for in one frame.
#[derive(Default)]
struct Asked {
    applies: bool,
    closes: bool,
}

/// What the cards of the drawer show.
fn cards_input<'a>(
    names: &'a [(BuiltinProfile, String)],
    yours: &'a [YourCard],
    draft: &'a ReadingDraft,
    declines: bool,
    suggested: Option<&'a Suggested>,
) -> CardsInput<'a> {
    CardsInput {
        names,
        yours,
        chosen_yours: draft.yours(),
        suggested,
        chosen: draft.profile,
        declines,
    }
}

impl Open {
    /// Asks for the sample of what is entered, or of the editor's text, if
    /// that changed. A choice that is not complete yet, such as a zone that
    /// is still being typed, keeps the sample before.
    fn ask_for_sample(&mut self, workbench: &mut Workbench) {
        let Ok(mut choice) = self.draft.choice() else {
            return;
        };
        if let Mode::Edit(pane) = &self.mode {
            choice.profile = Some(pane.text().to_owned());
        }
        self.count_yours(workbench);
        let profile = choice.profile.is_some().then_some(choice);
        let asked = (profile, self.from);
        if self.sampled.as_ref() == Some(&asked) {
            return;
        }
        match &asked.0 {
            Some(choice) => workbench.preview(self.source, choice, self.from),
            None => workbench.close_preview(),
        }
        self.sampled = Some(asked);
    }

    fn draw_content(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) -> Asked {
        let mut asked = Asked::default();
        let lacks = self.draft.lacks();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("How {} is read", self.title)).heading());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = ui.button("Close");
                let name = format!("Close how {} is read, without applying", self.title);
                ui.ctx()
                    .accesskit_node_builder(close.id, |node| node.set_label(name));
                follow_focus(ui, &close, palette);
                asked.closes = close.clicked();
            });
        });
        // What a small window has no room for scrolls; the buttons stay.
        let room = ui.available_height() - 2.0 * sizes::CONTROL_HEIGHT;
        ScrollArea::vertical()
            .id_salt("setup drawer")
            .max_height(room.max(sizes::CONTROL_HEIGHT))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.label(
                    "Times, levels and fields for the timeline, charts and metrics. The file is \
                     never changed.",
                );
                self.draw_own_buttons(ui, palette, workbench);
                let suggested = workbench.last_suggestion(self.source);
                let input = cards_input(
                    &self.names,
                    &self.yours,
                    &self.draft,
                    self.declines,
                    suggested,
                );
                let card_asked = self.cards.draw(ui, palette, &input);
                if let Some(asked) = card_asked {
                    self.card_asked(asked);
                    ui.ctx().request_repaint();
                }
                let fields = TimeFields {
                    title: &self.title,
                    file_year: match suggested {
                        Some(crate::Suggested::Ready(found)) => found.file_year,
                        _ => None,
                    },
                    // The narrow drawer keeps the focused card on screen;
                    // Tab reveals its fields through the normal focus path.
                    reveal: matches!(card_asked, Some(CardAsked::Choose(_)))
                        && ui.ctx().content_rect().width() >= sizes::DRAWER_WINDOW,
                };
                asked.applies |= draw_time_fields(ui, palette, &fields, &mut self.draft);
                ui.separator();
                ui.label(RichText::new("Your file, as this profile reads it").heading());
                self.draw_sample_buttons(ui, palette, workbench);
                self.is_utf8 = workbench
                    .session()
                    .source(self.source)
                    .and_then(|source| source.file())
                    .is_some_and(|file| file.encoding.encoding == SourceEncoding::Utf8);
                self.sample.draw(ui, palette, workbench, self.is_utf8);
            });
        let lacks = lacks.map(|lacks| format!("Before Apply: {lacks}."));
        // A zone or year that cannot be used is said as it is typed.
        let wrong = self.draft.choice().err().map(|why| safe(&why));
        let reason = self.problem.clone().or(wrong).or(lacks);
        ui.horizontal_wrapped(|ui| {
            let can_apply = reason.is_none();
            let apply = add_primary(ui, palette, can_apply, "Apply");
            let mut name = format!("Apply how {} is read", self.title);
            if let Some(reason) = &reason {
                name = format!("{name}. {reason}");
            }
            ui.ctx()
                .accesskit_node_builder(apply.id, |node| node.set_label(name));
            follow_focus(ui, &apply, palette);
            asked.applies = (asked.applies || apply.clicked()) && can_apply;
            let cancel = ui.button("Cancel");
            follow_focus(ui, &cancel, palette);
            asked.closes |= cancel.clicked();
            if let Some(reason) = &reason {
                let label = ui.label(reason.as_str());
                ui.ctx()
                    .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
            }
        });
        asked
    }

    /// What a card asked: to choose it, or to copy it into the editor.
    fn card_asked(&mut self, asked: CardAsked) {
        match asked {
            CardAsked::Choose(CardId::None) => {
                self.draft.profile = DraftProfile::None;
                self.declines = true;
            }
            CardAsked::Choose(CardId::Builtin(builtin)) => {
                self.draft.profile = DraftProfile::Builtin(builtin);
                self.declines = false;
            }
            CardAsked::Choose(CardId::Yours(place)) => {
                if let Some(card) = self.yours.get(place) {
                    let profile = card.profile.clone();
                    self.choose_yours(profile);
                }
            }
            CardAsked::Copy(id) => {
                let (text, name) = match id {
                    CardId::Builtin(builtin) => {
                        let name = self.names.iter().find(|(one, _)| *one == builtin);
                        (builtin.text(), name.map(|(_, name)| name.clone()))
                    }
                    CardId::Yours(place) => match self.yours.get(place) {
                        Some(card) => (card.profile.text.as_str(), Some(card.name.clone())),
                        None => return,
                    },
                    CardId::None => return,
                };
                let copy = copy_profile_text(text, &ProfileLimits::default());
                let origin = format!("from a copy of {}", name.unwrap_or_default());
                self.edit(copy.unwrap_or_else(|_| text.to_owned()), &origin);
            }
        }
        self.problem = None;
    }

    /// Chooses `profile`, one of the user's.
    fn choose_yours(&mut self, profile: YourProfile) {
        self.draft.choose_yours(profile);
        self.declines = false;
        self.problem = None;
    }

    /// Opens the editor with `text`.
    fn edit(&mut self, text: String, origin: &str) {
        self.mode = Mode::Edit(Box::new(EditPane::new(text, origin)));
    }

    /// Back to the cards from the editor or the load pane, with Your
    /// profiles as they are now.
    fn back_to_cards(&mut self, workbench: &Workbench) {
        self.mode = Mode::Cards;
        self.know_yours(workbench);
        self.focus_chosen_card(workbench);
    }

    /// Gives the keyboard to the chosen card when they are drawn next.
    fn focus_chosen_card(&mut self, workbench: &Workbench) {
        let suggested = workbench.last_suggestion(self.source);
        let input = cards_input(
            &self.names,
            &self.yours,
            &self.draft,
            self.declines,
            suggested,
        );
        self.cards.focus_chosen(&input);
    }

    /// Takes Your profiles from the workbench, keeping what each made of the
    /// sample.
    fn know_yours(&mut self, workbench: &Workbench) {
        let before = std::mem::take(&mut self.yours);
        self.yours = workbench
            .your_profiles()
            .all()
            .iter()
            .map(|profile| YourCard {
                name: safe(&profile.name),
                count: before
                    .iter()
                    .find(|card| card.profile.has_text(&profile.text))
                    .and_then(|card| card.count),
                profile: profile.clone(),
            })
            .collect();
    }

    /// Keeps what the sample made of the profile of yours that is chosen.
    fn count_yours(&mut self, workbench: &Workbench) {
        let (Mode::Cards, DraftProfile::Yours) = (&self.mode, self.draft.profile) else {
            return;
        };
        let Some(PreviewStage::Ready(report)) =
            workbench.preview_state().map(|preview| &preview.stage)
        else {
            return;
        };
        let Some(chosen) = self.draft.yours() else {
            return;
        };
        if let Some(card) = self
            .yours
            .iter_mut()
            .find(|card| card.profile.has_text(&chosen.text))
        {
            card.count = Some(ProfileCount::of(&report.preview));
        }
    }

    /// "Load a profile file…", and "Make a profile for this file…" when no
    /// built-in profile reads a time at its start, above the cards, so that
    /// they are seen first then.
    fn draw_own_buttons(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) {
        let fits_none = matches!(
            workbench.last_suggestion(self.source),
            Some(Suggested::Ready(found)) if found.profile.is_none()
        );
        if fits_none {
            ui.label("No built-in profile reads a time at the start of this file.");
        }
        ui.horizontal_wrapped(|ui| {
            if fits_none {
                let make = ui.button("Make a profile for this file…");
                follow_focus(ui, &make, palette);
                if make.clicked() {
                    let form = ProfileForm::new(&format!("Profile for {}", self.title));
                    self.edit(form.to_text(), "for this file");
                }
            }
            let load = ui.button("Load a profile file…");
            follow_focus(ui, &load, palette);
            if load.clicked() {
                self.mode = Mode::Load(LoadPane::new());
            }
        });
    }

    /// Where the sample starts, and the full preview.
    fn draw_sample_buttons(&mut self, ui: &mut Ui, palette: &Palette, workbench: &Workbench) {
        let has_profile = self.draft.profile != DraftProfile::None;
        let has_mark = workbench.marked_line(self.source).is_some();
        let takes_focus = std::mem::take(&mut self.takes_focus_back);
        ui.horizontal_wrapped(|ui| {
            for (from, text, can) in [
                (PreviewFrom::Start, "From the start", has_profile),
                (
                    PreviewFrom::Marked,
                    "From the marked line",
                    has_profile && has_mark,
                ),
            ] {
                let option = ui.add_enabled(can, Button::selectable(self.from == from, text));
                let mut name = format!("Sample {} of {}", text.to_lowercase(), self.title);
                if from == PreviewFrom::Marked && !has_mark {
                    name.push_str(". No line is marked");
                }
                ui.ctx()
                    .accesskit_node_builder(option.id, |node| node.set_label(name));
                follow_focus(ui, &option, palette);
                if option.clicked() {
                    self.from = from;
                    ui.ctx().request_repaint();
                }
            }
            let full = ui.add_enabled(has_profile, Button::new("Open full preview"));
            let name = format!(
                "Open the full preview of {}: records, fields and byte spans",
                self.title
            );
            ui.ctx()
                .accesskit_node_builder(full.id, |node| node.set_label(name));
            if takes_focus {
                full.request_focus();
                ui.ctx().request_repaint();
            }
            follow_focus(ui, &full, palette);
            if full.clicked() {
                self.full = Some(PreviewView::new(&self.title));
                ui.ctx().request_repaint();
            }
        });
        if has_profile && !has_mark {
            ui.weak("No line is marked.");
        }
    }

    /// The full preview of the sample, over the drawer. Back, Escape too,
    /// returns to the drawer with what was entered.
    fn draw_full_preview(&mut self, ui: &Ui, palette: &Palette, workbench: &Workbench) {
        let Some(view) = &mut self.full else {
            return;
        };
        let purpose = format!(
            "Preview of {}: what its profile makes of it, record by record.",
            view.title()
        );
        let frame = DialogFrame {
            title: "Parser preview",
            purpose: &purpose,
            width: sizes::PREVIEW_DIALOG,
        };
        let takes_focus = view.takes_focus();
        let modal = show_framed(
            ui,
            palette,
            frame,
            |ui| {
                view.draw(ui, palette, workbench);
                false
            },
            |ui, back| {
                let button = ui.button("Back");
                mark_focus(ui, &button, palette);
                if takes_focus {
                    button.request_focus();
                    ui.ctx().request_repaint();
                }
                *back = button.clicked();
            },
        );
        if modal.inner || modal.should_close() {
            self.full = None;
            self.takes_focus_back = true;
            ui.ctx().request_repaint();
        }
    }

    /// Takes the choice if it can be taken.
    fn apply(&mut self, workbench: &mut Workbench) -> Option<DrawerDone> {
        let choice = match self.draft.applicable() {
            Ok(choice) => choice,
            Err(problem) => {
                self.problem = Some(safe(&problem));
                return None;
            }
        };
        let changed = choice != *self.draft.before();
        let taken = if self.declines {
            workbench.decline_reading(self.source)
        } else {
            workbench.set_reading(self.source, choice)
        };
        match taken {
            Ok(()) => Some(DrawerDone::Applied(changed)),
            Err(problem) => {
                self.problem = Some(safe(&problem.to_string()));
                None
            }
        }
    }
}

/// Whether the control with the keyboard is in `area`.
fn has_focus_in(ui: &Ui, area: Rect) -> bool {
    let focused = ui.memory(|memory| memory.focused());
    let response = focused.and_then(|id| ui.ctx().read_response(id));
    response.is_some_and(|response| area.intersects(response.rect))
}

/// Names and reasons can quote files.
fn safe(text: &str) -> String {
    DisplayText::new(text, 0, 400).text().to_owned()
}
