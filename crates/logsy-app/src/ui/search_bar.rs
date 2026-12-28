use eframe::egui::accesskit::Live;
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    Button, Color32, Event, Frame, Id, Key, Label, Modifiers, Panel, RichText, TextEdit, TextStyle,
    TextWrapMode, Ui, vec2,
};

use super::focus_mark::mark_focus;
use super::search_switches::draw_switches;
use super::search_text::{SearchText, search_text};
use super::{Palette, sizes};
use crate::ui::icons::{Way, chevron_button, cross_button};
use crate::{SearchInput, SearchStage, Step, Workbench};

/// The bar in which the user says what to search for, and goes from match to
/// match. It is always there below the log that is shown, above the results.
#[derive(Default)]
pub(super) struct SearchBar {
    input: SearchInput,
    takes_focus: bool,
    /// Whether the bar had the keyboard in the last frame. Escape takes it
    /// away before the bar can see the key.
    had_focus: bool,
    /// The height it took in the last frame, for the room of the panels.
    height: f32,
}

/// What the user asks of the bar that other parts do.
#[derive(Default)]
pub(super) struct BarAsked {
    /// Down was pressed in the field: the list of matches takes the keyboard.
    pub(super) to_results: bool,
}

fn field_id() -> Id {
    Id::unique("what to search for")
}

impl SearchBar {
    /// Gives the field the keyboard, with what was entered last selected, so
    /// that typing replaces it. Nothing else moves.
    pub(super) fn focus(&mut self) {
        self.takes_focus = true;
    }

    /// The height it took in the last frame, or 0 when it was not drawn.
    pub(super) fn height(&self) -> f32 {
        self.height
    }

    /// Ends the search and leaves the keyboard to the log. The bar stays,
    /// with what was entered.
    pub(super) fn end(&mut self, ui: &Ui, workbench: &mut Workbench) {
        self.had_focus = false;
        workbench.end_search();
        // With nothing focused the log takes the keyboard. What is drawn
        // already still shows the search.
        ui.ctx().request_repaint();
    }

    /// Goes to the next or the previous match. Searches first if what is in
    /// the bar was not searched in the file that is shown. With nothing to
    /// search for, the field takes the keyboard.
    pub(super) fn step(&mut self, workbench: &mut Workbench, way: Step) {
        let shown = workbench.view().map(|view| view.source.id());
        let is_searched = workbench.active_search().is_some_and(|search| {
            Some(search.source()) == shown && search.input() == &self.input && !search.is_stale()
        });
        if is_searched {
            workbench.step_match(way);
        } else if self.input.text.is_empty() {
            self.focus();
        } else {
            workbench.search(self.input.clone());
        }
    }

    /// Draws the bar at the bottom of what is left of `ui`, above what was
    /// drawn there before. The list of results is drawn by another part.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        frame: Frame,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> BarAsked {
        let shown = Panel::bottom("search")
            .frame(frame)
            .show(ui, |ui| self.draw_inside(ui, palette, workbench));
        self.height = shown.response.rect.height();
        shown.inner
    }

    /// Forgets its height while it is not drawn.
    pub(super) fn hide(&mut self) {
        self.height = 0.0;
        self.had_focus = false;
    }

    fn draw_inside(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> BarAsked {
        let mut asked = BarAsked::default();
        if self.had_focus && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.end(ui, workbench);
            return asked;
        }
        let field_has_focus = ui.memory(|memory| memory.has_focus(field_id()));
        if field_has_focus
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown))
        {
            asked.to_results = true;
        }
        let mut has_focus = false;
        let mut notes = Vec::new();
        // Four groups, each set apart from the next: what is searched for and
        // how, the slot that starts or stops it, the way to the matches, and
        // what was found.
        let apart = |ui: &mut Ui| ui.add_space(sizes::GROUP_GAP - sizes::GAP);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = sizes::GAP;
            has_focus |= self.draw_field(ui, palette, workbench);
            has_focus |= draw_switches(ui, palette, &mut self.input);
            apart(ui);
            has_focus |= self.draw_slot(ui, workbench);
            apart(ui);
            has_focus |= self.draw_steps(ui, palette, workbench);
            apart(ui);
            notes = draw_state(ui, workbench);
        });
        draw_notes(ui, notes, workbench);
        self.had_focus = has_focus && !asked.to_results;
        asked
    }

    /// Draws the field and its cross, and searches or steps on Enter. Returns
    /// whether one of them has the keyboard, as the other parts do.
    fn draw_field(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) -> bool {
        let id = field_id();
        let hint = if self.input.is_regex {
            "Regular expression"
        } else {
            "Text to search for"
        };
        // Room is left for the cross beside it, in a narrow window too.
        let cross = ui.spacing().interact_size.y;
        let width = sizes::SEARCH_FIELD.min((ui.available_width() - cross).max(0.0));
        let field = TextEdit::singleline(&mut self.input.text)
            .id(id)
            .hint_text(hint)
            .desired_width(width);
        let response = ui.add(field).accessible_name(hint);
        mark_focus(ui, &response, palette);
        if std::mem::take(&mut self.takes_focus) {
            response.request_focus();
            select_all(ui, id, &self.input.text);
        }
        if response.lost_focus()
            && let Some(way) = entered(ui)
        {
            // The field keeps the keyboard, so that Enter goes on.
            response.request_focus();
            if self.input.text.is_empty() {
                // The search says why that cannot be.
                workbench.search(self.input.clone());
            } else {
                self.step(workbench, way);
            }
            ui.ctx().request_repaint();
        }
        let mut has_focus = response.has_focus();
        if !self.input.text.is_empty() {
            let clear = cross_button(ui, palette, "Clear the search text");
            has_focus |= clear.has_focus();
            if clear.clicked() {
                self.input.text.clear();
                self.takes_focus = true;
                ui.ctx().request_repaint();
            }
        }
        has_focus
    }

    /// Draws Search, or Stop while a search runs, in one slot as wide as
    /// the wider of them, so that nothing beside it moves.
    fn draw_slot(&mut self, ui: &mut Ui, workbench: &mut Workbench) -> bool {
        let is_running = is_running(workbench);
        let width = slot_width(ui);
        let name = if is_running { "Stop" } else { "Search" };
        let button = ui.add(Button::new(name).min_size(vec2(width, 0.0)));
        if button.clicked() {
            if is_running {
                workbench.stop_search();
            } else {
                workbench.search(self.input.clone());
                ui.ctx().request_repaint();
            }
        }
        button.has_focus()
    }

    /// Draws the ways to the previous and the next match.
    fn draw_steps(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) -> bool {
        let search = workbench.active_search();
        let has_matches = search.is_some_and(|search| search.totals().found > 0);
        let mut has_focus = false;
        for (names, way, step) in [
            (
                ("Previous match", "Previous match (Shift + F3)"),
                Way::Up,
                Step::Previous,
            ),
            (("Next match", "Next match (F3)"), Way::Down, Step::Next),
        ] {
            let button = chevron_button(ui, palette, names, way, has_matches);
            has_focus |= button.has_focus();
            if button.clicked() {
                self.step(workbench, step);
                ui.ctx().request_repaint();
            }
        }
        has_focus
    }
}

/// The width of the wider of Search and Stop, as a button.
fn slot_width(ui: &Ui) -> f32 {
    let font = TextStyle::Button.resolve(ui.style());
    let painter = ui.painter();
    let widest = ["Search", "Stop"]
        .into_iter()
        .map(|name| {
            let galley =
                painter.layout_no_wrap(name.to_owned(), font.clone(), Color32::PLACEHOLDER);
            galley.size().x
        })
        .fold(0.0, f32::max);
    widest + 2.0 * ui.spacing().button_padding.x
}

/// Selects all of the field's `text`.
fn select_all(ui: &Ui, id: Id, text: &str) {
    let end = CCursor::new(text.chars().count());
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let all = CCursorRange::two(CCursor::new(0), end);
    state.cursor.set_char_range(Some(all));
    TextEdit::store_state(ui.ctx(), id, state);
}

/// The way that Enter goes in this frame: back with Shift.
fn entered(ui: &Ui) -> Option<Step> {
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } => Some(if modifiers.shift {
                Step::Previous
            } else {
                Step::Next
            }),
            _ => None,
        })
    })
}

/// Says how the search goes, beside the field, and returns the notes for
/// below it. While it runs, a screen reader is told nothing by itself: the
/// numbers change many times a second.
fn draw_state(ui: &mut Ui, workbench: &mut Workbench) -> Vec<String> {
    let Some(search) = workbench.active_search() else {
        return Vec::new();
    };
    let source = search.source();
    let is_stale = search.is_stale();
    let label = workbench.session().source(source);
    let label = label.map_or_else(String::new, |source| source.label().to_owned());
    let view = workbench.view();
    let is_shown = view.as_ref().is_some_and(|view| view.source.id() == source);
    if !is_shown {
        let text = RichText::new(format!("The last search was in {label}.")).weak();
        ui.add(Label::new(text).wrap_mode(TextWrapMode::Extend));
        return Vec::new();
    }
    let text = match &view {
        Some(view) if !is_stale => view
            .search
            .as_deref()
            .map(|search| search_text(search, Some(view))),
        _ => None,
    };
    let text = text.or_else(|| {
        let search = workbench.active_search()?;
        Some(search_text(search, None))
    });
    let Some(SearchText { state, notes }) = text else {
        return Vec::new();
    };
    // Not wrapped into the row's start, so that it stays beside the field.
    let shown = ui.add(Label::new(state).wrap_mode(TextWrapMode::Extend));
    if !is_running(workbench) {
        let id = shown.id;
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_live(Live::Polite));
    }
    notes
}

fn is_running(workbench: &Workbench) -> bool {
    let search = workbench.active_search();
    search.is_some_and(|search| search.stage() == &SearchStage::Running)
}

/// The notes of the search, each in a line of its own under the field.
fn draw_notes(ui: &mut Ui, notes: Vec<String>, workbench: &Workbench) {
    if notes.is_empty() {
        return;
    }
    ui.vertical(|ui| {
        if !is_running(workbench) {
            ui.ctx()
                .accesskit_node_builder(ui.unique_id(), |node| node.set_live(Live::Polite));
        }
        for note in notes {
            // The reason of a wrong pattern points at a place below it.
            if note.contains('\n') {
                ui.label(RichText::new(note).monospace());
            } else {
                ui.label(note);
            }
        }
    });
}
