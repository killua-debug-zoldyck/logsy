//! The profile cards of the drawer, in two groups: Your profiles (loaded,
//! saved from the editor or brought back by a workspace) and the built-in
//! ones, then "Don't read this file". Each card shows its name, an example
//! line and how many of the first records it places on the timeline, with
//! "Copy" beside it to make a profile from it. Up and Down move between the
//! cards, Space or Enter chooses one; Tab reaches "Copy". Built-in cards
//! that read no time in this file are folded behind one button once they
//! are counted, unless one is chosen or suggested (UI polish P19).

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Align, Button, FontId, Key, Layout, Modifiers, RichText, Ui, vec2};
use logsy_parser::BuiltinProfile;

use crate::source_reading::DraftProfile;
use crate::ui::focus_mark::follow_focus;
use crate::ui::source_reading_text::{card_count, card_count_is_quiet, example};
use crate::ui::{Palette, sizes};
use crate::{ProfileCount, ReadingSuggestion, Suggested, YourProfile};

/// Which card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardId {
    /// One of Your profiles, by its place.
    Yours(usize),
    /// A built-in profile.
    Builtin(BuiltinProfile),
    /// "Don't read this file".
    None,
}

/// What the user asked of a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardAsked {
    /// Choose it.
    Choose(CardId),
    /// Make a new profile from a copy of it.
    Copy(CardId),
}

/// One of Your profiles as its card shows it.
pub(super) struct YourCard {
    pub(super) profile: YourProfile,
    /// Its name, safe to show.
    pub(super) name: String,
    /// What it made of the first records when the sample read with it.
    pub(super) count: Option<ProfileCount>,
}

/// One card as it is drawn.
struct Card<'a> {
    id: CardId,
    name: &'a str,
    /// A line that it reads, if one is known.
    example: Option<&'a str>,
    /// What it makes of the first records, in words.
    count: String,
    quiet_count: bool,
    suggested: bool,
}

/// What the cards keep between frames.
#[derive(Default)]
pub(super) struct ProfileCards {
    /// The card that takes the keyboard next, by its place among the shown.
    focus_next: Option<usize>,
    /// Whether the folded cards are shown.
    shows_folded: bool,
}

/// What the cards show.
pub(super) struct CardsInput<'a> {
    /// The names of the built-in profiles.
    pub(super) names: &'a [(BuiltinProfile, String)],
    /// Your profiles.
    pub(super) yours: &'a [YourCard],
    /// The one of yours that is chosen or that the source has, if any.
    pub(super) chosen_yours: Option<&'a YourProfile>,
    pub(super) suggested: Option<&'a Suggested>,
    pub(super) chosen: DraftProfile,
    /// Whether "Don't read this file" is chosen: no profile is not enough,
    /// as nothing may be chosen yet.
    pub(super) declines: bool,
}

impl CardsInput<'_> {
    fn is_chosen(&self, id: CardId) -> bool {
        match id {
            CardId::None => self.declines,
            CardId::Builtin(builtin) => self.chosen == DraftProfile::Builtin(builtin),
            CardId::Yours(place) => {
                let card = self.yours.get(place).map(|card| &card.profile.text);
                self.chosen == DraftProfile::Yours
                    && self
                        .chosen_yours
                        .zip(card)
                        .is_some_and(|(chosen, text)| chosen.has_text(text))
            }
        }
    }
}

impl ProfileCards {
    /// Gives the keyboard to the chosen card when they are drawn next; to
    /// the suggested one for a source that has no profile yet.
    pub(super) fn focus_chosen(&mut self, input: &CardsInput<'_>) {
        let cards = self.shown(input);
        let suggested = cards.iter().position(|card| card.suggested);
        let chosen = cards.iter().position(|card| input.is_chosen(card.id));
        self.focus_next = chosen.or(suggested).or(Some(0));
    }

    /// Draws the cards. Returns what the user asked of one: to choose one
    /// that is not chosen, or to copy one.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        input: &CardsInput<'_>,
    ) -> Option<CardAsked> {
        let folded = cards(input)
            .iter()
            .filter(|card| folds(card, input))
            .count();
        let cards = self.shown(input);
        let mut chosen = None;
        let mut focused = None;
        let focus_next = self.focus_next.take();
        let heading = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).color(palette.secondary_text));
        };
        for (place, card) in cards.iter().enumerate() {
            match card.id {
                CardId::Yours(0) => heading(ui, "Your profiles"),
                CardId::Builtin(builtin) if builtin == BuiltinProfile::ALL[0] => {
                    heading(ui, "Built-in");
                }
                CardId::None => {
                    self.draw_fold(ui, palette, folded);
                    heading(ui, "Or");
                }
                CardId::Yours(_) | CardId::Builtin(_) => {}
            }
            let is_chosen = input.is_chosen(card.id);
            // "Copy" beside the card, so that the cards take no more height.
            let copies = card.id != CardId::None;
            // The card's text leaves room for its own padding, the gap and
            // "Copy".
            let spacing = ui.spacing();
            let padding = 2.0 * spacing.button_padding.x;
            let beside = if copies {
                sizes::CARD_ACTION + spacing.item_spacing.x
            } else {
                0.0
            };
            let room = ui.available_width() - padding - beside;
            let row = ui.horizontal(|ui| {
                let job = layout(card, palette, room, is_chosen);
                // The card wraps in its own room, not in the whole row.
                let size = vec2(room, 0.0);
                let card = ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                    // As wide as its room, so that every "Copy" lines up.
                    let width = vec2(room + padding, 0.0);
                    ui.add(Button::selectable(is_chosen, job).wrap().min_size(width))
                });
                let button = card.inner;
                let copy = copies.then(|| ui.button("Copy"));
                (button, copy)
            });
            let (button, copy) = row.inner;
            let mut name = format!("{}. {}", card.name, card.count);
            if card.suggested {
                name.push_str(". Suggested");
            }
            ui.ctx().accesskit_node_builder(button.id, |node| {
                node.set_label(name);
                node.set_selected(is_chosen);
            });
            if focus_next == Some(place) {
                button.request_focus();
                ui.ctx().request_repaint();
            }
            follow_focus(ui, &button, palette);
            if button.has_focus() {
                focused = Some(place);
            }
            if button.clicked() && !is_chosen {
                chosen = Some(CardAsked::Choose(card.id));
            }
            if let Some(copy) = copy {
                let name = format!("Copy {} as a new profile of your own", card.name);
                ui.ctx()
                    .accesskit_node_builder(copy.id, |node| node.set_label(name));
                follow_focus(ui, &copy, palette);
                if copy.clicked() {
                    chosen = Some(CardAsked::Copy(card.id));
                }
            }
        }
        if let Some(place) = focused {
            let (up, down) = ui.input_mut(|input| {
                (
                    input.consume_key(Modifiers::NONE, Key::ArrowUp),
                    input.consume_key(Modifiers::NONE, Key::ArrowDown),
                )
            });
            let next = if up {
                place.checked_sub(1)
            } else if down {
                Some(place + 1).filter(|next| *next < cards.len())
            } else {
                None
            };
            if next.is_some() {
                self.focus_next = next;
                ui.ctx().request_repaint();
            }
        }
        chosen
    }
}

impl ProfileCards {
    /// The cards that are drawn, in their order.
    fn shown<'a>(&self, input: &CardsInput<'a>) -> Vec<Card<'a>> {
        let mut cards = cards(input);
        if !self.shows_folded {
            cards.retain(|card| !folds(card, input));
        }
        cards
    }

    /// The one button that shows or hides the folded cards.
    fn draw_fold(&mut self, ui: &mut Ui, palette: &Palette, folded: usize) {
        if folded == 0 {
            return;
        }
        let text = if self.shows_folded {
            format!("Hide the {folded} that read no time in this file")
        } else {
            format!("Show {folded} more that read no time in this file")
        };
        let fold =
            ui.add(Button::new(RichText::new(&text).color(palette.secondary_text)).frame(false));
        ui.ctx().accesskit_node_builder(fold.id, |node| {
            node.set_label(text);
            node.set_expanded(self.shows_folded);
        });
        follow_focus(ui, &fold, palette);
        if fold.clicked() {
            self.shows_folded = !self.shows_folded;
            ui.ctx().request_repaint();
        }
    }
}

/// Whether a card is folded away: a built-in one, counted, that reads no
/// time in this file and is not chosen. Cards that only need a zone or a
/// year stay, since their count says what to do. The suggested card is
/// never folded: a profile is suggested only if it read a time.
fn folds(card: &Card<'_>, input: &CardsInput<'_>) -> bool {
    matches!(card.id, CardId::Builtin(_)) && card.quiet_count && !input.is_chosen(card.id)
}

/// The cards in their order.
fn cards<'a>(input: &CardsInput<'a>) -> Vec<Card<'a>> {
    let found: Option<&ReadingSuggestion> = match input.suggested {
        Some(Suggested::Ready(found)) => Some(found),
        _ => None,
    };
    let mut cards = Vec::new();
    for (place, yours) in input.yours.iter().enumerate() {
        let count = yours.count.as_ref().map_or_else(
            || "yours; not counted yet: choose it and the sample counts it".to_owned(),
            card_count,
        );
        cards.push(Card {
            id: CardId::Yours(place),
            name: &yours.name,
            example: None,
            count,
            quiet_count: yours.count.as_ref().is_some_and(card_count_is_quiet),
            suggested: false,
        });
    }
    for (builtin, name) in input.names {
        let counted = found.map(|found| found.count(*builtin));
        let count = counted
            .as_ref()
            .map_or_else(|| "not counted yet".to_owned(), card_count);
        cards.push(Card {
            id: CardId::Builtin(*builtin),
            name,
            example: Some(example(*builtin)),
            count,
            quiet_count: counted.as_ref().is_some_and(card_count_is_quiet),
            suggested: found.is_some_and(|found| found.profile == Some(*builtin)),
        });
    }
    cards.push(Card {
        id: CardId::None,
        name: "Don't read this file",
        example: None,
        count: "Text only: search, bookmarks and highlights still work".to_owned(),
        quiet_count: false,
        suggested: false,
    });
    cards
}

/// A card's text: its name, the example line and its count. A quiet count
/// is Muted text, except on a chosen card, whose Selection fill leaves Muted
/// text 3.77:1 (DESIGN.md); there it is Secondary text, as debug lines are.
fn layout(card: &Card<'_>, palette: &Palette, width: f32, chosen: bool) -> LayoutJob {
    let text = FontId::proportional(sizes::INTERFACE_TEXT);
    let mono = FontId::monospace(sizes::INTERFACE_TEXT);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut name = card.name.to_owned();
    if card.suggested {
        name.push_str(" · Suggested");
    }
    job.append(
        &name,
        0.0,
        TextFormat::simple(text.clone(), palette.primary_text),
    );
    if let Some(example) = card.example {
        job.append(
            "\n",
            0.0,
            TextFormat::simple(text.clone(), palette.primary_text),
        );
        job.append(
            example,
            0.0,
            TextFormat::simple(mono, palette.secondary_text),
        );
    }
    job.append(
        &format!("\n{}", card.count),
        0.0,
        TextFormat::simple(
            text,
            if card.quiet_count && !chosen {
                palette.muted_text
            } else {
                palette.secondary_text
            },
        ),
    );
    job
}
