//! The controls of one highlight rule in the dialog that edits them.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{ComboBox, FontId, Id, Sense, TextEdit, Ui};
use logsy_workspace::{HighlightCue, HighlightStyle};

use super::entered::is_entered;
use super::focus_mark::{follow_focus, mark_focus, name_control};
use super::icons::{Way, chevron_button, cross_button};
use super::log_view::highlight_look::{draw_cue, mark_highlight};
use super::search_switches::draw_named_switches;
use super::{Palette, sizes};
use crate::DraftRule;

/// What the user asked of one rule.
#[derive(Default)]
pub(super) struct RuleAsked {
    pub(super) applies: bool,
    pub(super) moves_up: bool,
    pub(super) moves_down: bool,
    pub(super) removes: bool,
}

/// Draws rule `index` of `count` on one line, and lets the user change it:
/// its number, its pattern, which takes the rest of the line, the switches
/// of the search bar, its style with a sample, and the signs that move and
/// remove it. `takes_focus` gives its pattern the keyboard.
pub(super) fn draw_rule(
    ui: &mut Ui,
    palette: &Palette,
    (index, count): (usize, usize),
    rule: &mut DraftRule,
    takes_focus: bool,
) -> RuleAsked {
    let mut asked = RuleAsked::default();
    let number = index + 1;
    let whose = format!(", rule {number}");
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{number}."));
        let tail = ui
            .data(|data| data.get_temp::<f32>(tail_id()))
            .unwrap_or(0.0);
        // A wrapped row's available width is all of it, not what is left.
        let left = ui.max_rect().right() - ui.cursor().left();
        // In a narrow window the rest of the line goes under the pattern.
        let mut width = left - tail;
        if width < sizes::SEARCH_FIELD / 2.0 {
            width = left;
        }
        let field = TextEdit::singleline(&mut rule.input.text)
            .id(Id::unique(("highlight pattern", index)))
            .hint_text("Text to find")
            .desired_width(f32::INFINITY);
        let pattern = ui
            .add_sized([width, sizes::CONTROL_HEIGHT], field)
            .accessible_name(format!("Pattern of rule {number}"));
        follow_focus(ui, &pattern, palette);
        if takes_focus {
            pattern.request_focus();
        }
        asked.applies = is_entered(ui, &pattern);
        let (_, switches) = draw_named_switches(ui, palette, &mut rule.input, &whose);

        let styles = ComboBox::from_id_salt(("highlight style", index))
            .selected_text(style_text(rule.style))
            .width(sizes::STYLE_FIELD)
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
        let sample = draw_sample(ui, palette, rule.style);

        let up = (format!("Move rule {number} up"), "Move up");
        let up = chevron_button(ui, palette, (&up.0, up.1), Way::Up, index > 0);
        asked.moves_up = up.clicked();
        let down = (format!("Move rule {number} down"), "Move down");
        let can_go_down = number < count;
        let down = chevron_button(ui, palette, (&down.0, down.1), Way::Down, can_go_down);
        asked.moves_down = down.clicked();
        let remove = cross_button(ui, palette, &format!("Remove rule {number}"));
        asked.removes = remove.clicked();
        // Measured as drawn, for the next frame: the switches, the style,
        // the sample and the 3 signs, each after a space.
        let drawn = [&styles.response, &up, &down, &remove];
        let tail = switches
            + sample
            + drawn.iter().map(|one| one.rect.width()).sum::<f32>()
            + 6.0 * ui.spacing().item_spacing.x;
        ui.data_mut(|data| data.insert_temp(tail_id(), tail));
    });
    asked
}

/// Where the width of what follows the pattern on a rule's line is kept,
/// as the last frame drew it, so that every line ends at the body's right
/// edge.
fn tail_id() -> Id {
    Id::unique("highlight rule tail")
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
/// Returns its width.
fn draw_sample(ui: &mut Ui, palette: &Palette, style: HighlightStyle) -> f32 {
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
    place.width()
}
