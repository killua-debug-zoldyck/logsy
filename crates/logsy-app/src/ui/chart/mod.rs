//! The chart view that the charts share: a plot with a count or
//! number axis and a UTC time axis or one of value bins or ranks, keys and
//! the pointer to choose buckets, zoom and pan, and what screen readers say.
//! The marks are the caller's.

mod chart_actions;
mod chart_axes;
mod chart_export_text;
mod chart_export_view;
mod chart_input;
mod chart_legend;
mod chart_picture;
mod chart_text;
mod chart_view;
mod lacking_notes;
mod series_look;

pub(super) use chart_actions::{ChartAction, Done, draw_chart_actions, filter_timeline};
pub(super) use chart_export_text::picture_buckets;
pub(super) use chart_export_view::ChartExportView;
pub(super) use chart_legend::{LegendEntry, LegendSample, draw_fill, draw_legend};
pub(super) use chart_text::{events, period, safe, summary, untimed_note, width};
pub(super) use chart_view::{Across, ChartContent, ChartGeometry, ValueAxis, draw_chart};
pub(super) use lacking_notes::draw_lacking;
pub(super) use series_look::{draw_marker, draw_series_line, series_color};
