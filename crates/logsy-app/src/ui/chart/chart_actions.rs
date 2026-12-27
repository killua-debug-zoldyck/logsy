//! What the user can do with the chosen buckets of a chart, the same in
//! every chart: go to the first of their events in the log (Events chart),
//! list the records behind them, or make their time the time filter of the
//! timeline.

use eframe::egui::{Button, Ui};
use logsy_parser::TimeRange;

use crate::Workbench;
use crate::ui::Palette;
use crate::ui::focus_mark::follow_focus;

/// What was asked for the chosen buckets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ChartAction {
    /// Go to the first of their events in the log that is shown.
    GoTo,
    /// List the records of the part with this place among `lists`.
    List(usize),
    /// Make their time the time filter of the timeline.
    FilterTimeline,
}

/// "Go to" if `goes_to`, a button for each name of `lists`, then one for
/// the timeline, in the scrolled area under a chart, which follows the
/// keyboard to them. Nothing is drawn without chosen buckets. Returns what
/// was clicked.
pub(in crate::ui) fn draw_chart_actions(
    ui: &mut Ui,
    palette: &Palette,
    lists: &[String],
    (has_choice, goes_to): (bool, bool),
) -> Option<ChartAction> {
    if !has_choice {
        return None;
    }
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        if goes_to {
            let go = ui.add(Button::new("Go to"));
            ui.ctx().accesskit_node_builder(go.id, |node| {
                node.set_label("Go to the first of these events in the log");
            });
            follow_focus(ui, &go, palette);
            if go.clicked() {
                asked = Some(ChartAction::GoTo);
            }
        }
        for (index, name) in lists.iter().enumerate() {
            let list = ui.add(Button::new(name.as_str()));
            follow_focus(ui, &list, palette);
            if list.clicked() {
                asked = Some(ChartAction::List(index));
            }
        }
        let filter = ui.add(Button::new("Show this time in the timeline"));
        follow_focus(ui, &filter, palette);
        if filter.clicked() {
            asked = Some(ChartAction::FilterTimeline);
        }
    });
    asked
}

/// What a chart's action did that the rest of the window shows.
#[derive(Debug, Default)]
pub(in crate::ui) struct Done {
    /// Records are being found: the list shows them.
    pub(in crate::ui) lists: bool,
    /// Why it was not done.
    pub(in crate::ui) notice: Option<String>,
}

impl Done {
    pub(in crate::ui) fn listed() -> Self {
        Self {
            lists: true,
            notice: None,
        }
    }
}

/// Shows the timeline with only the events of `time`, the time of the
/// chosen buckets; `None` if they have none, which does nothing.
pub(in crate::ui) fn filter_timeline(workbench: &mut Workbench, time: Option<TimeRange>) -> Done {
    match time.map(|time| workbench.filter_timeline_by_time(time)) {
        None | Some(Ok(_)) => Done::default(),
        Some(Err(error)) => Done {
            lists: false,
            notice: Some(format!("The timeline cannot be shown: {error}.")),
        },
    }
}
