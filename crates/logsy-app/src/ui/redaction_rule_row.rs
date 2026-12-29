//! The controls of one redaction rule in the evidence dialog.

use eframe::egui::{Id, Response, TextEdit, Ui};
use logsy_search::CaseSensitivity;
use logsy_workspace::PatternDisclosure;

use super::entered::is_entered;
use super::focus_mark::name_control;
use super::{Palette, sizes};
use crate::DraftRedaction;
use crate::ui::check_marks::{check_box, radio};

/// What the user asked of one rule.
#[derive(Default)]
pub(super) struct RedactionRuleAsked {
    pub(super) previews: bool,
    pub(super) removes: bool,
}

/// Draws rule `index` and lets the user change it. `takes_focus` gives its
/// pattern the keyboard.
pub(super) fn draw_redaction_rule(
    ui: &mut Ui,
    palette: &Palette,
    index: usize,
    rule: &mut DraftRedaction,
    takes_focus: bool,
) -> RedactionRuleAsked {
    let mut asked = RedactionRuleAsked::default();
    let number = index + 1;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{number}."));
        let name = field(ui, &mut rule.name, ("redaction name", index), "Name");
        name_control(ui, palette, &name, format!("Name of rule {number}"));
        let pattern = field(
            ui,
            &mut rule.input.text,
            ("redaction pattern", index),
            "Text to find",
        );
        name_control(ui, palette, &pattern, format!("Pattern of rule {number}"));
        if takes_focus {
            pattern.request_focus();
        }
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
        ui.end_row();
        ui.label("Replace with");
        let replacement = field(
            ui,
            &mut rule.replacement,
            ("redaction replacement", index),
            "Replacement, may be empty",
        );
        name_control(
            ui,
            palette,
            &replacement,
            format!("Replacement of rule {number}"),
        );
        ui.end_row();
        // No default: the pattern is often the secret itself.
        ui.label("Manifest:");
        for (disclosure, text, label) in [
            (
                PatternDisclosure::Write,
                "shows the pattern",
                format!("The manifest shows the pattern of rule {number}"),
            ),
            (
                PatternDisclosure::Withhold,
                "withholds it",
                format!("The manifest withholds the pattern of rule {number}"),
            ),
        ] {
            let option = radio(ui, palette, rule.disclosure == Some(disclosure), text);
            name_control(ui, palette, &option, label);
            if option.clicked() {
                rule.disclosure = Some(disclosure);
            }
        }
        let remove = ui.button("Remove");
        name_control(ui, palette, &remove, format!("Remove rule {number}"));
        asked.removes = remove.clicked();
        asked.previews = [&name, &pattern, &replacement]
            .into_iter()
            .any(|field| is_entered(ui, field));
    });
    asked
}

fn field(ui: &mut Ui, text: &mut String, id: (&str, usize), hint: &str) -> Response {
    let field = TextEdit::singleline(text)
        .id(Id::unique(id))
        .hint_text(hint)
        .desired_width(sizes::REDACTION_FIELD);
    ui.add(field)
}
