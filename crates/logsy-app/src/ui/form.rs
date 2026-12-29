//! How the fields of a dialog are laid out, so that every dialog has one
//! structure and one rhythm (owner, after phase 5: "no structure or
//! rhythm"). A form is two columns: short labels on the left, each beside
//! what it names, and the controls on the right, which all start at one
//! edge and end at the body's right edge. Rows are 8 apart, the labels 12
//! from the controls, and the things in one cell 4 apart.

use eframe::egui::{Color32, Grid, Sense, TextStyle, Ui, vec2};

use super::sizes;

/// The width a row's control has, beside the column of labels.
pub(super) struct Form {
    pub(super) control: f32,
}

impl Form {
    /// The width of a slider in a row that writes `widest_value`, such as
    /// "24 px", after it.
    pub(super) fn slider(&self, ui: &Ui, widest_value: &str) -> f32 {
        (self.control - text_width(ui, widest_value) - sizes::GAP).max(sizes::CONTROL_HEIGHT)
    }
}

/// Draws a form whose rows `rows` draws with [`row`]; `labels` are all its
/// labels, which set the width of their column.
pub(super) fn form<R>(
    ui: &mut Ui,
    id: &str,
    labels: &[&str],
    rows: impl FnOnce(&mut Ui, &Form) -> R,
) -> R {
    let label = labels
        .iter()
        .map(|label| text_width(ui, label))
        .fold(0.0, f32::max);
    let control = (ui.available_width() - label - sizes::GROUP_GAP).max(sizes::CONTROL_HEIGHT);
    let shape = Form { control };
    Grid::new(id)
        .num_columns(2)
        .spacing(vec2(sizes::GROUP_GAP, sizes::GAP))
        .min_col_width(label)
        .show(ui, |ui| rows(ui, &shape))
        .inner
}

/// Draws one row of a form: `label`, or nothing in its column if it is
/// empty, beside what `add` draws, whose things are 4 apart.
pub(super) fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if label.is_empty() {
        ui.allocate_exact_size(vec2(0.0, 0.0), Sense::hover());
    } else {
        // At the top, beside the first control of its row, not in the
        // middle of a row of several.
        ui.vertical(|ui| {
            let text = ui.text_style_height(&TextStyle::Body);
            ui.add_space(((sizes::CONTROL_HEIGHT - text) / 2.0).max(0.0));
            ui.label(label);
        });
    }
    let added = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = sizes::SPACE;
            add(ui)
        })
        .inner;
    ui.end_row();
    added
}

/// Draws one part of a form without a column of labels: what `add` draws,
/// its things 4 apart.
pub(super) fn part<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = sizes::SPACE;
        add(ui)
    })
    .inner
}

fn text_width(ui: &Ui, text: &str) -> f32 {
    let font = TextStyle::Body.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    galley.size().x
}
