use std::collections::BTreeMap;

use eframe::egui::accesskit::Live;
use eframe::egui::{Button, TextStyle, Ui, WidgetText, vec2};
use logsy_io::{ResetReason, SourceStatus};
use logsy_model::{FileGeneration, SourceId};

use super::Palette;
use super::focus_mark::mark_focus;
use super::number_text::grouped;
use crate::{Availability, OpenView};

/// What is shown and done about a file that can change: following it and
/// lines that are new, in the row of the tabs, and what happened to the file,
/// above the log.
#[derive(Default)]
pub(super) struct LiveBar {
    /// Up to which generation the user has read that the file changed.
    dismissed: BTreeMap<SourceId, FileGeneration>,
}

impl LiveBar {
    /// Draws Follow and the button for new lines, in the row of the tabs.
    pub(super) fn draw_follow(&mut self, ui: &mut Ui, palette: &Palette, view: &mut OpenView<'_>) {
        let is_following = view.follow.is_following();
        let label = if is_following { "Following" } else { "Follow" };
        // As wide in both states, so that the row does not move under the
        // pointer when it is pressed (UI polish P12).
        let widest = WidgetText::from("Following")
            .into_galley(ui, None, f32::INFINITY, TextStyle::Button)
            .size()
            .x;
        let width = widest + 2.0 * ui.spacing().button_padding.x;
        let button = ui.add(Button::selectable(is_following, label).min_size(vec2(width, 0.0)));
        if is_following {
            mark_focus(ui, &button, palette);
        }
        let button = button.on_hover_text(if is_following {
            "New lines stay in view. Press to stay here"
        } else {
            "Go to the newest line and stay with it"
        });
        if button.clicked() {
            if is_following {
                view.pause();
            } else {
                view.resume();
            }
        }
        let new = view.follow.new_lines();
        if new > 0 {
            let noun = if new == 1 { "line" } else { "lines" };
            if ui.button(format!("{} new {noun}", grouped(new))).clicked() {
                view.resume();
            }
        }
    }

    /// Whether [`Self::draw_notices`] has anything to say about `view`.
    pub(super) fn has_notices(&self, view: &OpenView<'_>) -> bool {
        self.change(view).is_some() || view.follow.availability() != Availability::Live
    }

    /// Draws what happened to the file of `view`, above the log. Returns
    /// whether the user asks to try reading it again.
    pub(super) fn draw_notices(&mut self, ui: &mut Ui, view: &OpenView<'_>) -> bool {
        let mut retry = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(reason) = self.change(view) {
                let mut text = what_happened(reason).to_owned();
                if view.follow.anchor().is_some_and(|at| at.stale.is_some()) {
                    text.push_str(" Your place was in the old one.");
                }
                announce(ui, &text);
                if ui.small_button("Dismiss").clicked() {
                    let generation = view.now.index.generation();
                    self.dismissed.insert(view.source.id(), generation);
                }
            }
            match view.follow.availability() {
                Availability::Live => {}
                Availability::Missing => {
                    announce(
                        ui,
                        "There is no file at this path now. This is what was read before; \
                         Logsy waits for a new file.",
                    );
                }
                Availability::Unreachable(status) => {
                    let text = match status {
                        SourceStatus::Disconnected { .. } => {
                            "This file cannot be read. Logsy has stopped trying."
                        }
                        _ => "This file cannot be read now. Logsy keeps trying.",
                    };
                    announce(ui, text);
                    retry = ui.button("Try again").clicked();
                }
            }
        });
        retry
    }

    /// What happened to the file of `view` that the user has not dismissed.
    fn change(&self, view: &OpenView<'_>) -> Option<ResetReason> {
        let generation = view.now.index.generation();
        let is_unread = self.dismissed.get(&view.source.id()) != Some(&generation);
        let reason = view
            .now
            .reset
            .or_else(|| view.source.file()?.changed)
            .or_else(|| view.follow.anchor()?.stale);
        reason.filter(|_| is_unread)
    }

    /// Forgets closed sources.
    pub(super) fn keep_only(&mut self, is_open: impl Fn(SourceId) -> bool) {
        self.dismissed.retain(|source, _| is_open(*source));
    }
}

/// A text that a screen reader says when it appears. Only for what happens
/// seldom: never for lines that arrive, or their number.
fn announce(ui: &mut Ui, text: &str) {
    let label = ui.label(text);
    ui.ctx()
        .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
}

fn what_happened(reason: ResetReason) -> &'static str {
    match reason {
        ResetReason::Replaced => "The file was rotated or replaced. This is the new one.",
        ResetReason::Truncated => "The file was truncated. This is what was written since.",
        ResetReason::Reopened => {
            "The connection to the file was lost. It was opened again from its start."
        }
    }
}
