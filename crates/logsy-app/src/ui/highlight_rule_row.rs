//! The controls of one highlight rule in the dialog that edits them.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{ComboBox, FontId, Id, Sense, TextEdit, Ui};
use logsy_search::CaseSensitivity;
use logsy_workspace::{HighlightCue, HighlightStyle};

use super::entered::is_entered;
use super::focus_mark::{follow_focus, mark_focus, name_control};
use super::log_view::highlight_look::{draw_cue, mark_highlight};
use super::{Palette, sizes};
use crate::DraftRule;
use crate::ui::check_marks::check_box;

/// What the user asked of one rule.
#[derive(Default)]
pub(super) struct RuleAsked {
    pub(super) applies: bool,
    pub(super) moves_up: bool,
    pub(super) moves_down: bool,
    pub(super) removes: bool,
}

/// Draws rule `index` and lets the user change it. `takes_focus` gives its
/// pattern the keyboard.
pub(super) fn draw_rule(
    ui: &mut Ui,
    palette: &Palette,
    index: usize,
    rule: &mut DraftRule,
    takes_focus: bool,
) -> RuleAsked {
    let mut asked = RuleAsked::default();
    let number = index + 1;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{number}."));
        let field = TextEdit::singleline(&mut rule.input.text)
            .id(Id::unique(("highlight pattern", index)))
            .hint_text("Text to find")
            .desired_width(sizes::SEARCH_FIELD);
        let pattern = ui
            .add(field)
            .accessible_name(format!("Pattern of rule {number}"));
        follow_focus(ui, &pattern, palette);
        if takes_focus {
            pattern.request_focus();
        }
        asked.applies = is_entered(ui, &pattern);

        let regex = check_box(ui, palette, &mut rule.input.is_regex, "Regex");
        name_control(
            ui,
            palette,
            &regex,
            format!("Regular expression, rule {number}"),
        );
        let mut matches_case = rule.input.case == CaseSensitivity::Sensitive;
        let case = check_box(ui, palette, &mut matches_case, "Match case");
        rule.input.case = if matches_case {
            CaseSensitivity::Sensitive
        } else {
            CaseSensitivity::Insensitive
        };
        name_control(ui, palette, &case, format!("Match case, rule {number}"));
        // A regular expression says it itself, with `\b`.
        if !rule.input.is_regex {
            let word = check_box(ui, palette, &mut rule.input.whole_word, "Whole word");
            name_control(ui, palette, &word, format!("Whole word, rule {number}"));
        }

        let styles = ComboBox::from_id_salt(("highlight style", index))
            .selected_text(style_text(rule.style))
            .show_ui(ui, |ui| {
                for style in HighlightStyle::ALL {
                    let option = ui.selectable_value(&mut rule.style, style, style_text(style));
                    mark_focus(ui, &option, palette);
                }
            });
        name_control(
            ui,
            palette,
            &styles.response,
            format!("Style of rule {number}"),
        );
        draw_sample(ui, palette, rule.style);

        // The same place for the buttons of every rule, whatever the width
        // of its style.
        ui.end_row();
        for (text, label, asks) in [
            ("Up", format!("Move rule {number} up"), &mut asked.moves_up),
            (
                "Down",
                format!("Move rule {number} down"),
                &mut asked.moves_down,
            ),
            (
                "Remove",
                format!("Remove rule {number}"),
                &mut asked.removes,
            ),
        ] {
            let button = ui.button(text);
            name_control(ui, palette, &button, label);
            *asks = button.clicked();
        }
    });
    asked
}

/// A style with its sign besides colour, so that it can be chosen without
/// seeing colours.
fn style_text(style: HighlightStyle) -> String {
    let sign = match style.cue() {
        HighlightCue::DoubleUnderline => "double underline",
        HighlightCue::SolidUnderline => "underline",
        HighlightCue::DottedUnderline => "dotted underline",
        HighlightCue::DashedUnderline => "dashed underline",
        HighlightCue::Italic => "italic",
    };
    format!("{}, {sign}", style.label())
}

/// The text of the sample beside each rule's style.
const SAMPLE: &str = "Sample";

/// A word in `style`, drawn as the log draws it (DESIGN.md): its tint, and its
/// underline or italic. The style's name says it for screen readers.
fn draw_sample(ui: &mut Ui, palette: &Palette, style: HighlightStyle) {
    let mut format = TextFormat {
        font_id: FontId::monospace(sizes::LOG_TEXT),
        color: palette.primary_text,
        ..TextFormat::default()
    };
    mark_highlight(&mut format, palette, style, false);
    let mut job = LayoutJob::default();
    job.append(SAMPLE, 0.0, format);
    let galley = ui.painter().layout_job(job);
    let (place, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    let painter = ui.painter();
    painter.galley(place.min, galley, palette.primary_text);
    let bottom = place.max.y - sizes::THIN_LINE;
    draw_cue(painter, palette, style, [place.min.x, place.max.x], bottom);
}
